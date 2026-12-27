//! On-demand models: what the controller marks on an assembly's output, and how a group's assemblies share its card.
//!
//! The mark (`OnDemandMark`) is the one word the two programs share about a swap: the controller writes it on the output (`onDemand`),
//! the proxy reads it. `open` — the assembly is on the card and takes requests; `held` — it is not on the card, or it is giving the card
//! up, and a new request waits in its queue instead of being refused; `failed` — its start failed, and the requests that wait for it
//! hear why; `off` — its group is switched off (issue #333): a request hears why at once, for nothing comes onto the cards until an
//! operator switches the group on; `silent` — its machine does not report (issue #761): a request hears that at once and goes on to the next
//! row of its pool, for nobody knows when the machine is back. `CardShare` weighs one more assembly against the room left on the card and the
//! machine (issue #468), and beside others against the card with all of them at work (`SharedRoom`, issue #761). If there is too little room,
//! residents can give up their places after their minimum stay, with no answers or requests waiting, once their agents have been quiet the
//! group's wait since their last answers (`Stay`, issue #744): as few as free enough, all of them together (issue #751).

mod room;

pub use room::{Room, RoomShortage, SharedRoom, Shortfall};

use crate::coerce::Coerce;
use room::GivenBack;
use serde_json::{Value, json};
use std::cmp::Ordering;

/// What an output of an assembly of a group may be, for the requests that come to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnDemandState {
    /// On the card: it takes requests.
    Open,
    /// Not on the card, or giving it up: a request waits in its queue.
    Held,
    /// Its start failed: a request that waits for it hears these words.
    Failed(String),
    /// Its group is switched off (issue #333): a request hears these words at once, and waits for nothing.
    Off(String),
    /// Its machine is silent (issue #761): nobody knows whether it comes back, and a request hears these words at once. No failure of the model.
    Silent(String),
}

/// What the requests of an assembly that did not start are told beside the words of why (issue #755).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AfterFailure {
    /// A person stopped it as it loaded: a new request starts it again.
    pub stopped: bool,
    /// When its group tries it again, in seconds of the epoch: said where that is minutes away.
    pub retry_at: Option<i64>,
}

impl AfterFailure {
    /// The two as fields, each only where there is something to say.
    pub fn json(&self) -> Value {
        let mut said = json!({});
        if self.stopped {
            Coerce::put(&mut said, "stopped", json!(true));
        }
        if let Some(at) = self.retry_at {
            Coerce::put(&mut said, "retryAt", json!(at));
        }
        said
    }

    fn read(said: &Value) -> Self {
        Self { stopped: said.get("stopped") == Some(&Value::Bool(true)), retry_at: said.get("retryAt").and_then(Value::as_i64) }
    }
}

/// The controller's mark on the output of an assembly of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnDemandMark {
    /// The group's id.
    pub group: String,
    /// What a request finds there now.
    pub state: OnDemandState,
    /// Of a start that failed: what its requests are told beside its words.
    pub after: AfterFailure,
}

impl OnDemandMark {
    /// A temporary hold on a machine output, independent of membership (#767).
    pub const MOVE: &'static str = "@engine-move";

    /// The field of an output that carries it.
    pub const FIELD: &'static str = "onDemand";
    /// The kind of the refusal of an assembly whose start failed: its words are what the engine said.
    pub const FAILED: &'static str = "on_demand_failed";
    /// The kind of the refusal of an assembly whose group is switched off: nothing comes onto its cards until an operator switches it on (#333).
    pub const OFF: &'static str = "on_demand_off";
    /// The kind of the refusal of an assembly a person stopped as it loaded (#755).
    pub const STOPPED: &'static str = "on_demand_stopped";
    /// The kind of the refusal of an assembly whose machine is silent (#761).
    pub const SILENT: &'static str = "on_demand_silent";

    /// The refusal a request finds there now: the words of the journal and the kind a program branches on. None while it may wait or go.
    pub fn refusal(&self) -> Option<(&str, &'static str)> {
        match &self.state {
            OnDemandState::Open | OnDemandState::Held => None,
            OnDemandState::Off(why) => Some((why, Self::OFF)),
            OnDemandState::Silent(why) => Some((why, Self::SILENT)),
            OnDemandState::Failed(why) => Some((why, if self.after.stopped { Self::STOPPED } else { Self::FAILED })),
        }
    }

    /// The mark an output carries; none for an output of no group, or a mark that does not read — an output it cannot read is
    /// an output as any other, refused when it stands, never one that holds its requests for ever.
    pub fn read(output: &Value) -> Option<Self> {
        let said = output.get(Self::FIELD).filter(|said| said.is_object())?;
        let group = Coerce::stripped(said.get("group"));
        let state = match said.get("state").and_then(Value::as_str) {
            Some("open") => OnDemandState::Open,
            Some("held") => OnDemandState::Held,
            Some("failed") => OnDemandState::Failed(Coerce::stripped(said.get("why"))),
            Some("off") => OnDemandState::Off(Coerce::stripped(said.get("why"))),
            Some("silent") => OnDemandState::Silent(Coerce::stripped(said.get("why"))),
            _ => return None,
        };
        let after = if matches!(state, OnDemandState::Failed(_)) { AfterFailure::read(said) } else { AfterFailure::default() };
        (!group.is_empty()).then_some(Self { group, state, after })
    }

    /// The mark as an output carries it.
    pub fn json(&self) -> Value {
        match &self.state {
            OnDemandState::Open => json!({"group": self.group, "state": "open"}),
            OnDemandState::Held => json!({"group": self.group, "state": "held"}),
            OnDemandState::Failed(why) => {
                let mut said = json!({"group": self.group, "state": "failed", "why": why});
                Coerce::extend(&mut said, &self.after.json());
                said
            }
            OnDemandState::Off(why) => json!({"group": self.group, "state": "off", "why": why}),
            OnDemandState::Silent(why) => json!({"group": self.group, "state": "silent", "why": why}),
        }
    }
}

/// Why the assembly on the card gives it up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YieldWhy {
    /// An idle resident gives up its place because the waiting assembly needs more memory.
    NoRoom,
    /// There is memory for the start of the waiting one, and not for both of them at work (issue #761).
    AtWork,
}

impl YieldWhy {
    /// The reason code the group's wait exposes to the page.
    pub fn code(self) -> &'static str {
        match self {
            Self::NoRoom => "no-room",
            Self::AtWork => "at-work",
        }
    }
}

/// One assembly the card weighs: its requests and what its last run took of the card and the machine.
#[derive(Debug, Clone, PartialEq)]
pub struct ShareFacts {
    /// The assembly's cell ID.
    pub cell: String,
    /// The answers it gives now.
    pub running: usize,
    /// When its oldest waiting request entered the queue, if any.
    pub waiting_since: Option<f64>,
    /// When its last answer ended, if known.
    pub last_done: Option<f64>,
    /// For a waiting assembly, its measured startup cost. For a resident, the memory its stop could free on this card.
    pub card_mib: Option<f64>,
    /// What its last run held in RAM, if measured.
    pub ram_mib: Option<f64>,
    /// What it takes of the card at work (issue #761). Where nobody can say, only what it takes or holds now counts.
    pub work_mib: Option<f64>,
}

impl ShareFacts {
    /// It answers, or a request of it waits: its agent is not quiet.
    fn busy(&self) -> bool {
        self.running > 0 || self.waiting_since.is_some()
    }

    /// What its last run held is known: only then can a stop of it be weighed as room for another.
    fn measured(&self) -> bool {
        self.card_mib.is_some() || self.ram_mib.is_some()
    }

    /// What its run holds of the memory `short` is of is known.
    fn says(&self, short: &RoomShortage) -> bool {
        let part = match short {
            RoomShortage::Card { .. } => self.card_mib,
            RoomShortage::Ram { .. } => self.ram_mib,
        };
        part.is_some()
    }

    /// Whether one on a card is in the way of another there: all but one known to hold nothing of it, and to take nothing at work either.
    pub fn in_the_way(&self) -> bool {
        self.card_mib != Some(0.0) || self.grows() > 0.0
    }

    /// What its start takes, of one that waits.
    fn start(&self) -> Room {
        Room { card: self.card_mib, ram: self.ram_mib }
    }

    /// How much more of the card a resident comes to take at work than it holds now.
    fn grows(&self) -> f64 {
        // absent-ok: where either is not known, only what it holds now is weighed, as before #761.
        self.work_mib.zip(self.card_mib).map_or(0.0, |(work, held)| (work - held).max(0.0))
    }
}

/// How long a resident of a group's card keeps its place while another of the group waits for it (issues #468, #744): its slice — the
/// least time on the card, the group's «Отрезок, мин» — and the pause of its agent after its last answer, the group's «Ждать своего
/// агента, с»; both in seconds on the clock of `now`. A wait of 0 waits for nothing. The pause is measured on the assembly's answers: the
/// proxy says when its last one ended, not whose agent it was.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stay {
    /// The least time on the card, seconds.
    pub slice: f64,
    /// The pause its agent is given after its last answer, seconds.
    pub wait: f64,
}

impl Stay {
    /// The first moment `resident`, on the card since `since`, may give its place up by what is known at `now`: its slice run, and its
    /// agent quiet `wait` seconds since its last answer — or since its arrival, where it gave none since. While it answers or a request
    /// of it waits its pause has not begun, and ends `wait` after `now` at the soonest. None where the rule never moves it: what its run
    /// holds is not measured. The list of groups says this moment to the pages (`place`), worked out in `contract/on_demand_stay.json`.
    pub fn free_at(self, resident: &ShareFacts, since: f64, now: f64) -> Option<f64> {
        let quiet = if resident.busy() { now } else { Self::quiet_since(resident.last_done, since) };
        resident.measured().then(|| (since + self.slice).max(quiet + self.wait))
    }

    /// Whether `resident` gives its place up at `now`: nothing runs or waits, it is measured, its slice and its agent's pause are over.
    pub fn over(self, resident: &ShareFacts, since: f64, now: f64) -> bool {
        !resident.busy() && self.free_at(resident, since, now).is_some_and(|at| at <= now)
    }

    /// When the agent of a resident with nothing running has been quiet its wait, unless it asks meanwhile: the one rule of the pause where a
    /// path weighs no room (a pair's cards, `release_for_pair`).
    pub fn quiet_at(self, last_done: Option<f64>, since: f64) -> f64 {
        Self::quiet_since(last_done, since) + self.wait
    }

    /// Since when its agent is quiet: the end of its last answer, or its arrival where it answered nothing since it came.
    fn quiet_since(last_done: Option<f64>, since: f64) -> f64 {
        last_done.map_or(since, |done| done.max(since))
    }
}

/// What the card does for the next assembly in line.
#[derive(Debug, Clone, PartialEq)]
pub enum ShareStep {
    /// There is room to start it beside the other assemblies.
    Join(String),
    /// Idle assemblies give up their places so the next one can start.
    MakeRoom {
        /// The residents that stop, all of them before it starts: the longest silent first.
        from: Vec<String>,
        /// The waiting assembly that starts.
        to: String,
        /// Why it does not start beside them.
        why: YieldWhy,
    },
    /// Nothing waits, or the next assembly must keep waiting.
    Keep,
}

/// A resident that leaves for another, by what is known now.
#[derive(Debug, Clone, PartialEq)]
pub struct Leaver {
    /// Its cell ID.
    pub cell: String,
    /// The first moment it may leave (`Stay::free_at`), no sooner than now. While it answers this moves with the clock.
    pub at: f64,
}

/// Why nobody leaves for an assembly.
#[derive(Debug, Clone, PartialEq)]
pub enum NoPlace {
    /// The memory is too little with every resident gone.
    NoRoom(Shortfall),
    /// It is in the way of these, by cell ID, whose memory is not measured: the rule moves none of them.
    Unmeasured(Vec<String>),
}

/// A resident the rule may move, as one card weighs it.
struct Movable<'a> {
    on: &'a ShareFacts,
    since: f64,
    /// `Stay::free_at`, no sooner than now.
    at: f64,
}

impl Movable<'_> {
    /// Who may leave first: one that answers does later than one that may at the same moment.
    fn sooner(&self, other: &Self) -> Ordering {
        self.at.total_cmp(&other.at).then_with(|| self.on.busy().cmp(&other.on.busy()))
    }

    /// Who is silent longer: by the last answer, or the arrival when the proxy has no recent answer.
    fn quieter(&self, other: &Self) -> Ordering {
        let silent = |one: &Self| one.on.last_done.unwrap_or(one.since);
        silent(self)
            .total_cmp(&silent(other))
            .then_with(|| self.since.total_cmp(&other.since))
            .then_with(|| self.on.cell.cmp(&other.on.cell))
    }

    /// So many of `able`, the longest silent first, that leave `room` for `next`: of such sets the one whose last to answer is silent the
    /// longest, then the one before it. None where no so many do.
    fn enough<'b>(able: &[&'b Self], count: usize, room: SharedRoom, next: &ShareFacts) -> Option<Vec<&'b Self>> {
        if !room.with(GivenBack::most(able.iter().map(|one| one.on), count)).takes(next) {
            return None;
        }
        if count == 0 {
            return Some(Vec::new());
        }
        able.iter().enumerate().skip(count - 1).find_map(|(last, one)| {
            let mut set = Self::enough(able.get(..last)?, count - 1, room.with(GivenBack::of(one.on)), next)?;
            set.push(one);
            Some(set)
        })
    }
}

/// The rule for sharing a group's card among its assemblies.
pub struct CardShare;

impl CardShare {
    /// Each standing assembly comes with its time of arrival. The waiting assemblies are ordered by oldest request first.
    /// `stay` is how long a resident keeps its place before displacement, on the same clock as `now` and the request times. While one of
    /// those that must leave stays, nobody leaves.
    pub fn step(standing: &[(&ShareFacts, f64)], waiting: &[&ShareFacts], room: Room, stay: Stay, now: f64) -> ShareStep {
        let Some(next) = waiting.first() else {
            return ShareStep::Keep;
        };
        match Self::leaving(standing, next, room, stay, now) {
            Ok(leaving) if leaving.is_empty() => ShareStep::Join(next.cell.clone()),
            Ok(leaving) if leaving.iter().all(|one| stay.over(one.on, one.since, now)) => {
                let from = leaving.iter().map(|one| one.on.cell.clone()).collect();
                let why = SharedRoom::of(room, standing.iter().map(|(on, _)| *on)).why(next);
                ShareStep::MakeRoom { from, to: next.cell.clone(), why }
            }
            Ok(_) | Err(_) => ShareStep::Keep,
        }
    }

    /// Who of `standing` leaves for `next`, and when each may at the soonest, the longest silent first: nobody where there is room beside
    /// them. The answer `step` goes by, for the page to say and count down to (issue #751).
    pub fn place(
        standing: &[(&ShareFacts, f64)],
        next: &ShareFacts,
        room: Room,
        stay: Stay,
        now: f64,
    ) -> Result<Vec<Leaver>, NoPlace> {
        let leaving = Self::leaving(standing, next, room, stay, now)?;
        Ok(leaving.into_iter().map(|one| Leaver { cell: one.on.cell.clone(), at: one.at }).collect())
    }

    /// Of the sets of residents that free enough of the card and of the machine: the one that may leave first, the smallest of those, the
    /// longest silent of those. A start whose memory of the card is unknown needs the card to itself, and so does one whose memory at work does
    /// not fit beside any of them: all that hold something of the card leave, or nobody.
    fn leaving<'a>(
        standing: &[(&'a ShareFacts, f64)],
        next: &ShareFacts,
        room: Room,
        stay: Stay,
        now: f64,
    ) -> Result<Vec<Movable<'a>>, NoPlace> {
        let beside = SharedRoom::of(room, standing.iter().map(|(on, _)| *on));
        if beside.takes(next) {
            return Ok(Vec::new());
        }
        let movable = |(on, since): &(&'a ShareFacts, f64)| {
            stay.free_at(on, *since, now).map(|at| Movable { on, since: *since, at: at.max(now) })
        };
        let mut able: Vec<Movable> = standing.iter().filter_map(movable).collect();
        able.sort_by(Movable::quieter);
        let mut moments: Vec<&Movable> = able.iter().collect();
        moments.sort_by(|a, b| a.sooner(b));
        let set = moments.into_iter().find_map(|last| {
            let ready: Vec<&Movable> = able.iter().filter(|one| one.sooner(last).is_le()).collect();
            (0..=ready.len()).find_map(|count| Movable::enough(&ready, count, beside, next))
        });
        if let Some(set) = set {
            return Ok(set.into_iter().map(|one| Movable { ..*one }).collect());
        }
        let all_gone = able.iter().fold(room, |room, one| room.freed(one.on.card_mib, one.on.ram_mib));
        let short: Vec<RoomShortage> = all_gone.shortages(next.start()).collect();
        // A part of a memory that nobody measured may be enough yet: that memory is not said to be short.
        let certain = |one: &&RoomShortage| standing.iter().all(|(on, _)| on.says(one));
        let lacks: Vec<RoomShortage> = short.iter().filter(certain).copied().collect();
        if !lacks.is_empty() {
            return Err(NoPlace::NoRoom(Shortfall { lacks, without: able.iter().map(|one| one.on.cell.clone()).collect() }));
        }
        let stays = |on: &ShareFacts| if short.is_empty() { !on.measured() } else { short.iter().any(|one| !on.says(one)) };
        let mut unmeasured: Vec<String> = standing.iter().filter(|(on, _)| stays(on)).map(|(on, _)| on.cell.clone()).collect();
        unmeasured.sort();
        Err(NoPlace::Unmeasured(unmeasured))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLICE: f64 = 300.0;
    /// The slice and the pause of the live groups: 5 min and 10 s (the owner's choice of 2026-11-29).
    const STAY: Stay = Stay { slice: SLICE, wait: 10.0 };
    const NOW: f64 = 1_000.0;
    const OLD: f64 = 100.0;
    const TIGHT: Room = Room { card: Some(1_024.0), ram: None };

    fn share(
        cell: &str,
        running: usize,
        waiting_since: Option<f64>,
        last_done: Option<f64>,
        card_mib: Option<f64>,
    ) -> ShareFacts {
        ShareFacts { cell: cell.to_string(), running, waiting_since, last_done, card_mib, ram_mib: None, work_mib: card_mib }
    }

    /// `facts` of one seen to take so much of the card at work.
    fn at_work(facts: ShareFacts, work_mib: f64) -> ShareFacts {
        ShareFacts { work_mib: Some(work_mib), ..facts }
    }

    fn waiting() -> ShareFacts {
        share("next", 0, Some(980.0), None, Some(8_192.0))
    }

    fn resident(cell: &str, last_done: f64) -> ShareFacts {
        share(cell, 0, None, Some(last_done), Some(8_192.0))
    }

    fn makes_room(cell: &str) -> ShareStep {
        all_make_room(&[cell])
    }

    fn all_make_room(cells: &[&str]) -> ShareStep {
        ShareStep::MakeRoom {
            from: cells.iter().map(ToString::to_string).collect(),
            to: "next".to_string(),
            why: YieldWhy::NoRoom,
        }
    }

    /// The same, where the start alone would have found room.
    fn all_make_room_at_work(cells: &[&str]) -> ShareStep {
        ShareStep::MakeRoom {
            from: cells.iter().map(ToString::to_string).collect(),
            to: "next".to_string(),
            why: YieldWhy::AtWork,
        }
    }

    /// `next` waits and needs so much of the card.
    fn needs(card_mib: f64) -> ShareFacts {
        share("next", 0, Some(980.0), None, Some(card_mib))
    }

    /// A card of 32 GiB, the owner's own figures (#751): a big model of 20.8 GiB and a small one of 5, 6 GiB free.
    const BESIDE: Room = Room { card: Some(6.0), ram: None };

    fn big_and_small(big_done: f64, small_done: f64) -> [ShareFacts; 2] {
        [share("big", 0, None, Some(big_done), Some(20.8)), share("small", 0, None, Some(small_done), Some(5.0))]
    }

    #[test]
    fn the_card_takes_the_next_while_it_fits() {
        let on = resident("a", 800.0);
        let first = waiting();
        let second = share("second", 0, Some(990.0), None, Some(1_024.0));
        let room = Room { card: Some(8_192.0), ram: None };
        assert_eq!(
            CardShare::step(&[(&on, OLD)], &[&first, &second], room, STAY, NOW),
            ShareStep::Join(first.cell),
            "equal to the space left fits, and the oldest request goes first"
        );
    }

    /// Issue #761, by the figures of the fault: 32 607 MiB, 405 of them the driver's. The two took 12 686 and 16 152 as they started and stood side by
    /// side; at work they take 15 496 and 16 882, and one of them fell for want of memory five times in a night.
    #[test]
    fn two_share_a_card_only_where_it_holds_both_at_work() {
        let step = |held: f64, start: f64, work: f64| {
            let on = at_work(share("on", 0, None, Some(800.0), Some(held)), 15_496.0);
            let room = Room { card: Some(32_607.0 - 405.0 - held), ram: None };
            CardShare::step(&[(&on, OLD)], &[&at_work(needs(start), work)], room, STAY, NOW)
        };
        let join = ShareStep::Join("next".to_string());
        for held in [12_686.0, 14_000.0, 15_496.0] {
            assert_eq!(
                step(held, 16_152.0, 16_882.0),
                all_make_room_at_work(&["on"]),
                "{held} MiB now, and it grows by the rest"
            );
            assert_eq!(step(held, 16_152.0, 16_707.0), all_make_room_at_work(&["on"]), "{held} MiB now: a MiB too many");
            assert_eq!(step(held, 16_152.0, 16_706.0), join, "{held} MiB now: to the last MiB");
        }
        assert_eq!(step(12_686.0, 19_517.0, 19_517.0), all_make_room(&["on"]), "negative: the start itself finds too little");
        assert_eq!(step(16_050.0, 16_152.0, 16_152.0), join, "it holds more now than it was seen to: it grows by nothing");
    }

    #[test]
    fn two_small_ones_stand_side_by_side() {
        let on = at_work(share("on", 1, None, None, Some(560.0)), 582.0);
        let next = at_work(needs(2_200.0), 2_336.0);
        let room = Room { card: Some(24_000.0 - 560.0), ram: None };
        assert_eq!(CardShare::step(&[(&on, NOW)], &[&next], room, STAY, NOW), ShareStep::Join("next".to_string()));
    }

    /// What a model takes at work refuses nobody: one that takes more than its whole card gets the card to itself, as it did before.
    #[test]
    fn one_larger_at_work_than_the_card_gets_it_alone() {
        let big = at_work(share("big", 0, None, Some(700.0), Some(10_000.0)), 12_000.0);
        let small = at_work(share("small", 0, None, Some(800.0), Some(2_000.0)), 2_500.0);
        let cpu = share("cpu", 1, None, None, Some(0.0));
        let next = at_work(needs(14_000.0), 40_000.0);
        let room = Room { card: Some(20_202.0), ram: None };
        let step = |standing: &[(&ShareFacts, f64)]| CardShare::step(standing, &[&next], room, STAY, NOW);
        assert_eq!(step(&[]), ShareStep::Join("next".to_string()), "an empty card is its");
        assert_eq!(
            step(&[(&small, OLD), (&big, OLD)]),
            all_make_room_at_work(&["big", "small"]),
            "whoever stayed, it would not fit"
        );
        assert_eq!(
            step(&[(&cpu, NOW), (&small, OLD)]),
            all_make_room_at_work(&["small"]),
            "one on the processor is in nobody's way"
        );
        assert_eq!(step(&[(&cpu, NOW)]), ShareStep::Join("next".to_string()));
        let answers = ShareFacts { running: 1, ..small.clone() };
        assert_eq!(step(&[(&big, OLD), (&answers, OLD)]), ShareStep::Keep, "it waits its turn");
        let place = |standing: &[(&ShareFacts, f64)]| CardShare::place(standing, &next, room, STAY, NOW);
        assert_eq!(
            place(&[(&big, OLD), (&answers, OLD)]),
            leaves(&[("big", NOW), ("small", NOW + 10.0)]),
            "and is told its turn"
        );
        let unmeasured = ShareFacts { card_mib: None, work_mib: None, ..small.clone() };
        assert_eq!(place(&[(&big, OLD), (&unmeasured, OLD)]), Err(NoPlace::Unmeasured(vec!["small".to_string()])));
        assert_eq!(
            CardShare::place(&[(&big, OLD)], &at_work(needs(30_203.0), 40_000.0), room, STAY, NOW),
            short(&[RoomShortage::Card { need: 30_203.0, left: 30_202.0 }], &["big"]),
            "too large as it starts: the figures are those of the start"
        );
    }

    /// An engine that loads its model for the first request holds nothing of the card till then. It is in the way of another all the same: by what it takes at
    /// work.
    #[test]
    fn one_that_takes_the_card_only_at_work_is_in_the_way_too() {
        let lazy = at_work(share("lazy", 0, None, Some(800.0), Some(0.0)), 15_496.0);
        let room = Room { card: Some(32_202.0), ram: None };
        let step = |next: &ShareFacts| CardShare::step(&[(&lazy, OLD)], &[next], room, STAY, NOW);
        assert_eq!(step(&at_work(needs(16_152.0), 16_707.0)), all_make_room_at_work(&["lazy"]));
        assert_eq!(step(&at_work(needs(16_152.0), 16_706.0)), ShareStep::Join("next".to_string()));
        assert_eq!(
            step(&share("next", 0, Some(980.0), None, None)),
            all_make_room(&["lazy"]),
            "one of unknown size needs the card to itself"
        );
        let next = at_work(needs(0.0), 16_707.0);
        assert_eq!(step(&next), all_make_room_at_work(&["lazy"]), "and one that waits, whose start takes nothing");
    }

    /// Those that stand side by side stay so, much as they grew since: the rule moves nobody for that. One more needs room at work beside them, and one that
    /// takes nothing of the card needs none.
    #[test]
    fn those_side_by_side_are_parted_by_nobody_but_one_that_waits() {
        let a = at_work(share("a", 0, None, Some(700.0), Some(10_000.0)), 13_000.0);
        let b = at_work(share("b", 0, None, Some(800.0), Some(8_000.0)), 9_500.0);
        let standing = [(&a, OLD), (&b, OLD)];
        let room = Room { card: Some(2_000.0), ram: None };
        let step = |waiting: &[&ShareFacts]| CardShare::step(&standing, waiting, room, STAY, NOW);
        assert_eq!(step(&[]), ShareStep::Keep, "4 500 MiB more at work, and 2 000 are free");
        assert_eq!(step(&[&needs(1_000.0)]), all_make_room_at_work(&["a"]), "one of them is enough, the longest silent");
        assert_eq!(step(&[&needs(0.0)]), ShareStep::Join("next".to_string()), "on the processor");
    }

    /// Nobody can say what the one or the other takes at work: only what it takes now is weighed, as before #761.
    #[test]
    fn what_nobody_can_say_of_the_work_weighs_nothing() {
        let unsaid = |facts: ShareFacts| ShareFacts { work_mib: None, ..facts };
        let on = share("on", 0, None, Some(800.0), Some(12_686.0));
        let room = Room { card: Some(19_516.0), ram: None };
        for (on, next) in [
            (unsaid(on.clone()), at_work(needs(16_152.0), 19_516.0)),
            (at_work(on.clone(), 30_000.0), unsaid(needs(16_152.0))),
            (ShareFacts { card_mib: None, ..at_work(on, 30_000.0) }, at_work(needs(16_152.0), 19_516.0)),
        ] {
            assert_eq!(CardShare::step(&[(&on, OLD)], &[&next], room, STAY, NOW), ShareStep::Join("next".to_string()), "{on:?}");
        }
    }

    /// The figures the page says of the wait: what it takes at work, and what they leave of the card then.
    #[test]
    fn the_room_at_work_is_said_with_its_figures() {
        let on = at_work(share("on", 0, None, Some(800.0), Some(12_686.0)), 15_496.0);
        let next = at_work(needs(16_152.0), 16_882.0);
        let beside =
            |free: f64, staying: &[&ShareFacts]| SharedRoom::of(Room { card: Some(free), ram: None }, staying.iter().copied());
        let room = beside(19_516.0, &[&on]);
        assert_eq!(room.short_at_work(&next), Some(RoomShortage::Card { need: 16_882.0, left: 16_706.0 }));
        assert_eq!((room.takes(&next), room.why(&next)), (false, YieldWhy::AtWork));
        let tight = beside(10_000.0, &[&on]);
        assert_eq!((tight.takes(&next), tight.why(&next)), (false, YieldWhy::NoRoom), "the start itself finds too little");
        let alone = beside(19_516.0, &[]);
        assert_eq!((alone.takes(&next), alone.short_at_work(&next)), (true, None), "alone on the card it is short of nothing");
        assert_eq!((YieldWhy::NoRoom.code(), YieldWhy::AtWork.code()), ("no-room", "at-work"));
    }

    /// Issue #751: nothing says it fits beside anybody, so it needs the card to itself. An empty card is that already (#333).
    #[test]
    fn a_start_of_unknown_size_takes_the_card_once_all_of_it_is_free() {
        let next = share("next", 0, Some(980.0), None, None);
        let roomy = Room { card: Some(30_000.0), ram: None };
        assert_eq!(CardShare::step(&[], &[&next], TIGHT, STAY, NOW), ShareStep::Join("next".to_string()));
        let (quiet, small) = (resident("a", 700.0), share("b", 0, None, Some(800.0), Some(512.0)));
        let standing = [(&small, OLD), (&quiet, OLD)];
        assert_eq!(
            CardShare::step(&standing, &[&next], roomy, STAY, NOW),
            all_make_room(&["a", "b"]),
            "all of them, whatever is free"
        );
        for stays in [
            ShareFacts { running: 1, ..small.clone() },
            ShareFacts { waiting_since: Some(999.0), ..small.clone() },
            ShareFacts { last_done: Some(NOW - 2.0), ..small.clone() },
            ShareFacts { card_mib: None, ..small.clone() },
        ] {
            assert_eq!(
                CardShare::step(&[(&stays, OLD), (&quiet, OLD)], &[&next], roomy, STAY, NOW),
                ShareStep::Keep,
                "{stays:?}"
            );
        }
        let unknown_ram = ShareFacts { ram_mib: None, ..needs(1_024.0) };
        assert_eq!(
            CardShare::step(&standing, &[&unknown_ram], Room { ram: Some(1.0), ..roomy }, STAY, NOW),
            ShareStep::Join("next".to_string()),
            "negative: only the card's figure asks for an empty card"
        );
    }

    /// The machine read its cards and found nobody of `cpu` there: its stop gives nothing of the card, and nobody waits for it. It leaves for
    /// the machine's memory as any.
    #[test]
    fn a_start_of_unknown_size_waits_for_nobody_that_holds_nothing_of_the_card() {
        let next = share("next", 0, Some(980.0), None, None);
        let cpu = ShareFacts { ram_mib: Some(20_480.0), running: 1, ..share("cpu", 0, None, Some(700.0), Some(0.0)) };
        let on = ShareFacts { ram_mib: Some(1_024.0), ..resident("on", 800.0) };
        let room = Room { card: Some(23_552.0), ram: Some(8_192.0) };
        let step = |standing: &[(&ShareFacts, f64)], next: &ShareFacts| CardShare::step(standing, &[next], room, STAY, NOW);
        assert_eq!(step(&[(&cpu, NOW)], &next), ShareStep::Join("next".to_string()), "it came just now, and answers");
        assert_eq!(step(&[(&cpu, NOW), (&on, OLD)], &next), makes_room("on"), "negative: `on` holds 8 GiB there");
        let (quiet, big) = (ShareFacts { running: 0, ..cpu.clone() }, ShareFacts { ram_mib: Some(24_576.0), ..next.clone() });
        assert_eq!(step(&[(&on, OLD), (&quiet, OLD)], &big), all_make_room(&["cpu", "on"]), "9 GiB are not 24, 29 are");
        assert_eq!(step(&[(&on, OLD), (&cpu, OLD)], &big), ShareStep::Keep, "it answers");
    }

    #[test]
    fn a_start_of_unknown_size_the_machine_has_no_memory_for_moves_nobody() {
        let next = ShareFacts { card_mib: None, ram_mib: Some(20_480.0), ..waiting() };
        let on = ShareFacts { ram_mib: Some(4_096.0), ..resident("on", 800.0) };
        let step = |free: f64| CardShare::step(&[(&on, OLD)], &[&next], Room { card: Some(1_024.0), ram: Some(free) }, STAY, NOW);
        assert_eq!(step(12_288.0), ShareStep::Keep, "16 GiB with the resident gone");
        assert_eq!(step(16_384.0), makes_room("on"));
    }

    #[test]
    fn as_many_leave_as_are_needed_and_no_more() {
        let [big, small] = big_and_small(900.0, 800.0);
        for (need, leave) in [(30.9, &["small", "big"][..]), (25.0, &["big"]), (10.0, &["small"])] {
            for standing in [[(&big, OLD), (&small, OLD)], [(&small, OLD), (&big, OLD)]] {
                assert_eq!(CardShare::step(&standing, &[&needs(need)], BESIDE, STAY, NOW), all_make_room(leave), "{need} GiB");
            }
        }
        let [big, small] = big_and_small(800.0, 900.0);
        assert_eq!(
            CardShare::step(&[(&big, OLD), (&small, OLD)], &[&needs(10.0)], BESIDE, STAY, NOW),
            makes_room("big"),
            "either is enough"
        );
        assert_eq!(
            CardShare::step(&[(&big, OLD), (&small, OLD)], &[&needs(32.0)], BESIDE, STAY, NOW),
            ShareStep::Keep,
            "nor both"
        );
    }

    #[test]
    fn nobody_leaves_while_one_of_the_needed_stays() {
        let [big, small] = big_and_small(900.0, 800.0);
        let next = needs(30.9);
        for stays in [
            ShareFacts { running: 1, ..small.clone() },
            ShareFacts { waiting_since: Some(999.0), ..small.clone() },
            ShareFacts { last_done: Some(NOW - 2.0), ..small.clone() },
            ShareFacts { card_mib: None, ..small.clone() },
        ] {
            assert_eq!(CardShare::step(&[(&big, OLD), (&stays, OLD)], &[&next], BESIDE, STAY, NOW), ShareStep::Keep, "{stays:?}");
        }
        assert_eq!(
            CardShare::step(&[(&big, OLD), (&small, NOW - 5.0)], &[&next], BESIDE, STAY, NOW),
            ShareStep::Keep,
            "its slice runs"
        );
        assert_eq!(CardShare::step(&[(&big, OLD), (&small, OLD)], &[&next], BESIDE, STAY, NOW), all_make_room(&["small", "big"]));
    }

    /// The machine's memory is weighed as the card's is: the smaller of the two on the card may be the one that holds it.
    #[test]
    fn the_machine_s_memory_chooses_who_leaves_too() {
        let with = |cell: &str, done: f64, ram: f64| ShareFacts { ram_mib: Some(ram), ..resident(cell, done) };
        let (lean, fat, third) = (with("lean", 700.0, 1_024.0), with("fat", 800.0, 20_480.0), with("third", 900.0, 9_000.0));
        let next = ShareFacts { ram_mib: Some(24_576.0), ..waiting() };
        let standing = [(&lean, OLD), (&fat, OLD), (&third, OLD)];
        let step = |ram: f64| CardShare::step(&standing, &[&next], Room { card: Some(1_024.0), ram: Some(ram) }, STAY, NOW);
        assert_eq!(step(6_000.0), makes_room("fat"), "lean is silent longer, and frees 1 GiB of the 18 missing");
        assert_eq!(step(4_000.0), all_make_room(&["lean", "fat"]));
        assert_eq!(step(1_024.0), all_make_room(&["fat", "third"]), "with lean instead of third 22 GiB of the 24");
    }

    /// Who may leave now goes first, though one alone would do later: two silent ones before one that answers for an hour.
    #[test]
    fn those_who_may_leave_now_go_before_one_who_may_later() {
        let (a, b) = (share("a", 0, None, Some(700.0), Some(10.0)), share("b", 0, None, Some(800.0), Some(10.0)));
        let busy = share("busy", 1, None, Some(500.0), Some(20.0));
        let full = Room { card: Some(0.0), ram: None };
        for stay in [STAY, Stay { wait: 0.0, ..STAY }] {
            let standing = [(&busy, OLD), (&a, OLD), (&b, OLD)];
            assert_eq!(CardShare::step(&standing, &[&needs(20.0)], full, stay, NOW), all_make_room(&["a", "b"]), "{stay:?}");
            assert_eq!(CardShare::step(&standing, &[&needs(10.0)], full, stay, NOW), makes_room("a"), "{stay:?}");
        }
    }

    fn leaves(said: &[(&str, f64)]) -> Result<Vec<Leaver>, NoPlace> {
        Ok(said.iter().map(|(cell, at)| Leaver { cell: cell.to_string(), at: *at }).collect())
    }

    /// Who and when, for the page (#751): the soonest moment a set that is enough may leave, and it is the same answer the pass goes by.
    #[test]
    fn the_place_says_who_leaves_and_when_at_the_soonest() {
        let [big, small] = big_and_small(NOW - 4.0, 800.0);
        let place = |standing: &[(&ShareFacts, f64)], need: f64| CardShare::place(standing, &needs(need), BESIDE, STAY, NOW);
        assert_eq!(place(&[(&big, OLD), (&small, OLD)], 6.0), leaves(&[]), "beside them");
        assert_eq!(
            place(&[(&big, OLD), (&small, 800.0)], 30.9),
            leaves(&[("small", 1_100.0), ("big", 1_006.0)]),
            "each at its own moment"
        );
        assert_eq!(
            place(&[(&big, OLD), (&small, 800.0)], 10.0),
            leaves(&[("big", 1_006.0)]),
            "sooner than the one silent longer"
        );
        assert_eq!(place(&[(&big, OLD), (&small, OLD)], 10.0), leaves(&[("small", NOW)]), "long due: now");
        let answers = ShareFacts { running: 1, ..big.clone() };
        assert_eq!(place(&[(&answers, OLD), (&small, OLD)], 25.0), leaves(&[("big", NOW + 10.0)]), "its answer, then its pause");
        assert_eq!(
            place(&[(&big, OLD), (&small, OLD)], 32.0),
            short(&[RoomShortage::Card { need: 32.0, left: 31.8 }], &["small", "big"]),
            "nor both"
        );
        let unmeasured = ShareFacts { card_mib: None, ..small.clone() };
        assert_eq!(place(&[(&big, OLD), (&unmeasured, OLD)], 30.9), Err(NoPlace::Unmeasured(vec!["small".to_string()])));
        assert_eq!(
            place(&[(&big, OLD), (&unmeasured, OLD)], 25.0),
            leaves(&[("big", 1_006.0)]),
            "negative: it is not in the way"
        );
        let unknown = share("next", 0, Some(980.0), None, None);
        let alone = |other: &ShareFacts| CardShare::place(&[(&big, OLD), (other, OLD)], &unknown, BESIDE, STAY, NOW);
        assert_eq!(alone(&small), leaves(&[("small", NOW), ("big", 1_006.0)]));
        assert_eq!(alone(&unmeasured), Err(NoPlace::Unmeasured(vec!["small".to_string()])));
    }

    /// Nobody leaves, and with all who may gone some memory is still too little: named are those whose part of that very memory is not
    /// measured (#751), for the others give all they hold. The words of the page are made of these names.
    #[test]
    fn those_in_the_way_are_named_by_the_memory_that_stays_short() {
        let on = |cell: &str, card_mib, ram_mib| ShareFacts { ram_mib, ..share(cell, 0, None, Some(OLD), card_mib) };
        let place = |standing: [&ShareFacts; 2], card_mib: f64, ram_mib: f64| {
            let next = ShareFacts { ram_mib: Some(ram_mib), ..needs(card_mib) };
            let room = Room { card: Some(1_024.0), ram: Some(1_000.0) };
            CardShare::place(&standing.map(|one| (one, OLD)), &next, room, STAY, NOW)
        };
        let named = |cells: &[&str]| Err(NoPlace::Unmeasured(cells.iter().map(ToString::to_string).collect()));
        let whole = on("whole", Some(8_192.0), Some(5_000.0));
        let (no_card, no_ram) = (on("no-card", None, Some(100.0)), on("no-ram", Some(8_192.0), None));
        assert_eq!(place([&whole, &no_card], 20_000.0, 4_000.0), named(&["no-card"]), "they leave RAM enough, not the card");
        assert_eq!(place([&whole, &no_ram], 16_000.0, 30_000.0), named(&["no-ram"]), "they leave the card enough, not the RAM");
        assert_eq!(place([&no_ram, &no_card], 20_000.0, 1_100.0), named(&["no-card"]), "one of the other memory is not blamed");
        let (first, second) = (on("a", None, None), on("b", None, None));
        assert_eq!(place([&second, &first], 20_000.0, 500.0), named(&["a", "b"]), "in one order, whatever the list's");
        assert_eq!(place([&no_ram, &no_card], 20_000.0, 30_000.0), named(&["no-card", "no-ram"]), "neither memory is certain");
        let other = ShareFacts { cell: "other".to_string(), ..whole.clone() };
        assert_eq!(
            place([&whole, &other], 20_000.0, 4_000.0),
            short(&[RoomShortage::Card { need: 20_000.0, left: 17_408.0 }], &["other", "whole"]),
            "negative: all is measured"
        );
    }

    fn short(lacks: &[RoomShortage], without: &[&str]) -> Result<Vec<Leaver>, NoPlace> {
        let without = without.iter().map(ToString::to_string).collect();
        Err(NoPlace::NoRoom(Shortfall { lacks: lacks.to_vec(), without }))
    }

    /// Issue #755: the machine lacked 2 GiB of its memory, the card had room, and the page named the card. Each memory that stays short with
    /// every resident gone is said, with what the start needs of it and what there would be.
    #[test]
    fn each_memory_that_stays_short_is_said_with_its_figures() {
        let on = |cell: &str, done: f64, card: f64, ram: f64| ShareFacts {
            ram_mib: Some(ram),
            ..share(cell, 0, None, Some(done), Some(card))
        };
        let (first, second) = (on("first", 700.0, 20_000.0, 20_480.0), on("second", 800.0, 1_000.0, 0.0));
        let room = Room { card: Some(9_000.0), ram: Some(14_336.0) };
        let place = |standing: &[(&ShareFacts, f64)], card: f64, ram: f64| {
            CardShare::place(standing, &ShareFacts { ram_mib: Some(ram), ..needs(card) }, room, STAY, NOW)
        };
        let both = [(&second, OLD), (&first, OLD)];
        let ram = RoomShortage::Ram { need: 36_864.0, left: 34_816.0 };
        let card = RoomShortage::Card { need: 30_001.0, left: 30_000.0 };
        assert_eq!(place(&both, 25_000.0, 36_864.0), short(&[ram], &["first", "second"]), "the card has room without them");
        assert_eq!(place(&both, 30_001.0, 8_192.0), short(&[card], &["first", "second"]), "the machine has");
        assert_eq!(place(&both, 30_001.0, 36_864.0), short(&[ram, card], &["first", "second"]), "neither has");
        assert!(place(&both, 30_000.0, 34_816.0).is_ok(), "negative: as much as there is");
    }

    /// A memory somebody's part of is not measured may be enough yet: only the other one is said to be short.
    #[test]
    fn a_memory_that_may_be_enough_is_not_said_short() {
        let on = |cell: &str, card, ram| ShareFacts { ram_mib: ram, ..share(cell, 0, None, Some(OLD), card) };
        let whole = on("whole", Some(8_192.0), Some(5_000.0));
        let place = |other: &ShareFacts, card: f64, ram: f64| {
            let next = ShareFacts { ram_mib: Some(ram), ..needs(card) };
            CardShare::place(&[(&whole, OLD), (other, OLD)], &next, Room { card: Some(1_024.0), ram: Some(1_000.0) }, STAY, NOW)
        };
        let ram = RoomShortage::Ram { need: 30_000.0, left: 6_100.0 };
        assert_eq!(place(&on("a", None, Some(100.0)), 20_000.0, 30_000.0), short(&[ram], &["a", "whole"]));
        let card = RoomShortage::Card { need: 20_000.0, left: 17_408.0 };
        assert_eq!(place(&on("b", Some(8_192.0), None), 20_000.0, 30_000.0), short(&[card], &["b", "whole"]));
    }

    /// Every card of 2, 3 and 4 residents over a grid of sizes, silences and arrivals, against the rule said the other way round: all the
    /// sets are laid out, and the one that leaves is the first by its moment, its size and its silence. Their order in the list changes nothing.
    /// So with what each takes at work (#761): a set is enough where those that stay fit beside the next one then, or nobody stays on the card.
    #[test]
    fn the_set_that_leaves_is_the_smallest_of_the_soonest_and_the_longest_silent_of_those() {
        let mut seed = 7_u64;
        let mut pick = |of: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % of
        };
        let (mut left, mut kept) = ([0; 5], 0);
        for round in 0..6_000 {
            let count = 2 + round % 3;
            let residents: Vec<(ShareFacts, f64)> = (0..count)
                .map(|at| {
                    let card_mib = (pick(8) > 0).then(|| if pick(8) > 0 { 1.0 + pick(9) as f64 } else { 0.0 });
                    let facts = ShareFacts {
                        cell: format!("r{at}"),
                        running: usize::from(pick(6) == 0),
                        waiting_since: None,
                        last_done: (pick(5) > 0).then(|| 600.0 + 50.0 * pick(9) as f64),
                        card_mib,
                        ram_mib: (pick(8) > 0).then(|| pick(5) as f64),
                        work_mib: card_mib.filter(|held| *held > 0.0).map(|held| held + pick(5) as f64 - 1.0),
                    };
                    (facts, 600.0 + 50.0 * pick(4) as f64)
                })
                .collect();
            let start = (pick(12) > 0).then(|| 1.0 + pick(16) as f64);
            let work_mib = start.map(|start| start + pick(4) as f64 * pick(5) as f64);
            let next = ShareFacts { ram_mib: Some(pick(9) as f64), card_mib: start, work_mib, ..waiting() };
            let room = Room { card: Some(pick(8) as f64), ram: Some(pick(6) as f64) };
            let silent = |(facts, since): &(ShareFacts, f64)| facts.last_done.unwrap_or(*since);
            let expected = (0_u32..1 << count)
                .filter_map(|mask| {
                    let set: Vec<&(ShareFacts, f64)> =
                        (0..count).filter(|at| mask & (1 << at) != 0).map(|at| &residents[at]).collect();
                    let held =
                        |figure: fn(&ShareFacts) -> Option<f64>| set.iter().filter_map(|(facts, _)| figure(facts)).sum::<f64>();
                    let stay = (0..count).filter(|at| mask & (1 << at) == 0).map(|at| &residents[at].0);
                    let on_card: Vec<&ShareFacts> = stay.filter(|facts| facts.card_mib != Some(0.0)).collect();
                    let grow = on_card.iter().filter_map(|on| Some((on.work_mib? - on.card_mib?).max(0.0))).sum::<f64>();
                    let left = room.card? + held(|facts| facts.card_mib);
                    let enough = next.card_mib.is_none_or(|need| left >= need)
                        && room.ram? + held(|facts| facts.ram_mib) >= next.ram_mib?
                        && (on_card.is_empty() || next.work_mib.is_some_and(|work| left - grow >= work));
                    let mut moment = (NOW, false);
                    for (facts, since) in &set {
                        let at = STAY.free_at(facts, *since, NOW)?.max(NOW);
                        moment = if (at, facts.running > 0) > moment { (at, facts.running > 0) } else { moment };
                    }
                    let mut silence: Vec<(f64, f64, String)> =
                        set.iter().map(|one| (silent(one), one.1, one.0.cell.clone())).collect();
                    silence.sort_by(|a, b| b.partial_cmp(a).unwrap());
                    enough.then_some((moment, set.len(), silence))
                })
                .min_by(|a, b| a.partial_cmp(b).unwrap());
            let mut standing: Vec<(&ShareFacts, f64)> = residents.iter().map(|(facts, since)| (facts, *since)).collect();
            for turn in 0..count {
                standing.rotate_left(turn);
                let said = CardShare::place(&standing, &next, room, STAY, NOW).ok().map(|leavers| {
                    let mut cells: Vec<String> = leavers.into_iter().map(|leaver| leaver.cell).collect();
                    cells.reverse();
                    cells
                });
                let cells =
                    expected.as_ref().map(|(_, _, silence)| silence.iter().map(|(_, _, cell)| cell.clone()).collect::<Vec<_>>());
                assert_eq!(said, cells, "round {round}: {standing:?} for {next:?} in {room:?}");
            }
            match &expected {
                Some((_, size, _)) => left[*size] += 1,
                None => kept += 1,
            }
        }
        assert!(left.iter().all(|count| *count > 20) && kept > 100, "negative: the grid holds every case: {left:?}, {kept}");
    }

    /// A card of forty small ones is weighed at once: the pass has a second.
    #[test]
    fn a_crowded_card_is_weighed_at_once() {
        let crowd: Vec<ShareFacts> = (0..40)
            .map(|at| ShareFacts {
                ram_mib: Some(300.0 + f64::from(at % 7)),
                ..share(&format!("r{at:02}"), 0, None, Some(500.0 + f64::from(at)), Some(500.0 + f64::from(at % 5)))
            })
            .collect();
        let grown: Vec<ShareFacts> = (0..40).map(|at| at_work(crowd[at].clone(), 503.0 + (at % 3) as f64)).collect();
        let standing: Vec<(&ShareFacts, f64)> = grown.iter().map(|facts| (facts, OLD)).collect();
        for (work, leave) in [(9_003.0, 18), (9_004.0, 19), (40_000.0, 40)] {
            let next = ShareFacts { ram_mib: Some(5_000.0), ..at_work(needs(9_000.0), work) };
            let began = std::time::Instant::now();
            let place = CardShare::place(&standing, &next, Room { card: Some(0.0), ram: Some(0.0) }, STAY, NOW);
            assert_eq!(place.map(|leavers| leavers.len()), Ok(leave), "{work} at work");
            assert!(began.elapsed().as_millis() < 500, "{work} at work: {:?}", began.elapsed());
        }
        let standing: Vec<(&ShareFacts, f64)> = crowd.iter().map(|facts| (facts, OLD)).collect();
        for (card, ram) in [(9_000.0, 5_000.0), (9_040.0, 5_000.0), (8_000.0, 5_440.0), (9_020.0, 5_430.0), (30_000.0, 5_000.0)] {
            let next = ShareFacts { ram_mib: Some(ram), ..needs(card) };
            let began = std::time::Instant::now();
            let place = CardShare::place(&standing, &next, Room { card: Some(0.0), ram: Some(0.0) }, STAY, NOW);
            let said = place.map(|leavers| leavers.len());
            if card > 21_000.0 {
                assert!(matches!(said, Err(NoPlace::NoRoom(_))), "{card}, {ram}: {said:?}");
            } else {
                assert_eq!(said, Ok(18), "{card}, {ram}");
            }
            assert!(began.elapsed().as_millis() < 500, "{card}, {ram}: {:?}", began.elapsed());
        }
    }

    #[test]
    fn no_said_room_is_no_refusal() {
        let next = waiting();
        assert_eq!(CardShare::step(&[], &[&next], Room::default(), STAY, NOW), ShareStep::Join(next.cell));
    }

    #[test]
    fn the_one_that_answered_last_keeps_its_place() {
        let recent = resident("a", 900.0);
        let older = resident("c", 800.0);
        assert_eq!(CardShare::step(&[(&recent, OLD), (&older, OLD)], &[&waiting()], TIGHT, STAY, NOW), makes_room("c"));
    }

    #[test]
    fn an_assembly_with_answers_or_a_queue_is_not_the_victim() {
        let next = waiting();
        let on = resident("on", 800.0);
        for busy in [ShareFacts { running: 1, ..on.clone() }, ShareFacts { waiting_since: Some(999.0), ..on }] {
            assert_eq!(CardShare::step(&[(&busy, OLD)], &[&next], TIGHT, STAY, NOW), ShareStep::Keep);
        }
    }

    #[test]
    fn a_start_younger_than_the_slice_keeps_its_place() {
        let on = resident("on", 800.0);
        assert_eq!(CardShare::step(&[(&on, NOW - SLICE + 0.1)], &[&waiting()], TIGHT, STAY, NOW), ShareStep::Keep);
    }

    #[test]
    fn the_share_rule_uses_the_slice_only_as_a_minimum() {
        let busy = ShareFacts { running: 1, ..resident("on", 800.0) };
        let quiet = resident("on", 800.0);
        let next = waiting();
        for since in [NOW - SLICE, NOW - SLICE - 100.0] {
            assert_eq!(CardShare::step(&[(&quiet, since)], &[&next], TIGHT, STAY, NOW), makes_room("on"));
            assert_eq!(CardShare::step(&[(&busy, since)], &[&next], TIGHT, STAY, NOW), ShareStep::Keep);
            assert_eq!(
                CardShare::step(&[(&quiet, since)], &[&next], Room { card: Some(20_000.0), ram: None }, STAY, NOW),
                ShareStep::Join("next".to_string())
            );
        }
    }

    #[test]
    fn an_unmeasured_assembly_is_never_the_victim() {
        for done in [None, Some(800.0)] {
            let unknown = share("on", 0, None, done, None);
            assert_eq!(CardShare::step(&[(&unknown, OLD)], &[&waiting()], TIGHT, STAY, NOW), ShareStep::Keep);
        }
    }

    #[test]
    fn a_measured_resident_without_recent_answers_yields_only_when_idle_after_its_slice() {
        let on = share("on", 0, None, None, Some(31_666.0));
        let next = share("next", 0, Some(734.0), None, Some(21_342.0));
        let room = Room { card: Some(462.0), ram: None };
        let since = NOW - SLICE;
        let step = |cell: &ShareFacts, now| CardShare::step(&[(cell, since)], &[&next], room, STAY, now);
        assert_eq!(step(&on, NOW - 0.1), ShareStep::Keep);
        assert_eq!(step(&ShareFacts { running: 1, ..on.clone() }, NOW), ShareStep::Keep);
        assert_eq!(step(&ShareFacts { waiting_since: Some(999.0), ..on.clone() }, NOW), ShareStep::Keep);
        assert_eq!(step(&on, NOW), makes_room("on"));
    }

    #[test]
    fn without_a_recent_answer_idle_time_starts_at_arrival() {
        let quiet = share("quiet", 0, None, None, Some(8_192.0));
        let other = resident("other", 500.0);
        for (arrival, expected) in [(400.0, "quiet"), (600.0, "other")] {
            let standing = [(&quiet, arrival), (&other, OLD)];
            assert_eq!(CardShare::step(&standing, &[&waiting()], TIGHT, STAY, NOW), makes_room(expected));
        }
    }

    #[test]
    fn freeing_the_place_must_be_enough() {
        let too_small = share("on", 0, None, Some(800.0), Some(1_024.0));
        assert_eq!(CardShare::step(&[(&too_small, OLD)], &[&waiting()], TIGHT, STAY, NOW), ShareStep::Keep);
    }

    #[test]
    fn an_equal_share_is_decided_the_same_way() {
        let d = resident("d", 800.0);
        let b = resident("b", 800.0);
        let next = waiting();
        for standing in [[(&d, OLD), (&b, OLD)], [(&b, OLD), (&d, OLD)]] {
            assert_eq!(CardShare::step(&standing, &[&next], TIGHT, STAY, NOW), makes_room("b"));
        }
        assert_eq!(CardShare::step(&[(&b, OLD + 1.0), (&d, OLD)], &[&next], TIGHT, STAY, NOW), makes_room("d"));
    }

    #[test]
    fn a_resident_keeps_its_place_through_its_agent_s_pause() {
        // Issue #744: the slice is over and nothing runs or waits, but its agent had its answer 2 s ago — its next request may come.
        let quiet = |done: f64| resident("on", done);
        let next = waiting();
        assert_eq!(CardShare::step(&[(&quiet(NOW - 2.0), OLD)], &[&next], TIGHT, STAY, NOW), ShareStep::Keep);
        assert_eq!(CardShare::step(&[(&quiet(NOW - 10.0), OLD)], &[&next], TIGHT, STAY, NOW), makes_room("on"), "10 s of quiet");
        let none = Stay { wait: 0.0, ..STAY };
        assert_eq!(
            CardShare::step(&[(&quiet(NOW), OLD)], &[&next], TIGHT, none, NOW),
            makes_room("on"),
            "negative: 0 waits for nothing"
        );
    }

    #[test]
    fn the_pause_counts_from_the_arrival_when_it_answered_nothing_since() {
        let stay = Stay { slice: 60.0, wait: 120.0 };
        let next = waiting();
        for done in [None, Some(NOW - 500.0)] {
            let on = share("on", 0, None, done, Some(8_192.0));
            assert_eq!(
                CardShare::step(&[(&on, NOW - 100.0)], &[&next], TIGHT, stay, NOW),
                ShareStep::Keep,
                "{done:?}: 100 s on the card"
            );
            assert_eq!(CardShare::step(&[(&on, NOW - 120.0)], &[&next], TIGHT, stay, NOW), makes_room("on"), "{done:?}: 120 s");
        }
    }

    #[test]
    fn the_quietest_of_two_residents_gives_its_place_up_once_its_own_pause_is_over() {
        let next = waiting();
        let (long_ago, just_now) = (resident("a", 900.0), resident("b", NOW - 3.0));
        assert_eq!(CardShare::step(&[(&just_now, OLD), (&long_ago, OLD)], &[&next], TIGHT, STAY, NOW), makes_room("a"));
        assert_eq!(
            CardShare::step(&[(&just_now, OLD)], &[&next], TIGHT, STAY, NOW),
            ShareStep::Keep,
            "negative: b's agent may come back"
        );
    }

    #[test]
    fn a_pair_s_path_waits_for_the_same_pause() {
        assert!(STAY.quiet_at(Some(NOW - 2.0), OLD) > NOW);
        assert!(STAY.quiet_at(Some(NOW - 10.0), OLD) <= NOW);
        assert!(STAY.quiet_at(None, NOW - 5.0) > NOW, "no answer since it came: from its arrival");
        assert!(Stay { wait: 0.0, ..STAY }.quiet_at(Some(NOW), OLD) <= NOW);
    }

    #[test]
    fn nobody_waits_nothing_changes() {
        assert_eq!(CardShare::step(&[(&resident("on", 800.0), OLD)], &[], TIGHT, STAY, NOW), ShareStep::Keep);
    }

    #[test]
    fn the_card_and_the_machine_are_weighed_separately() {
        let next = ShareFacts { ram_mib: Some(20_480.0), ..waiting() };
        let on = ShareFacts { ram_mib: Some(4_096.0), ..resident("on", 800.0) };
        let room = Room { card: Some(16_384.0), ram: Some(12_288.0) };
        assert_eq!(
            CardShare::step(&[(&on, OLD)], &[&next], room, STAY, NOW),
            ShareStep::Keep,
            "the card is large enough, but even with the resident gone the machine has only 16 GiB for a 20 GiB start"
        );
        let room = Room { ram: Some(16_384.0), ..room };
        assert_eq!(CardShare::step(&[(&on, OLD)], &[&next], room, STAY, NOW), makes_room("on"));
        let room = Room { ram: None, ..room };
        assert_eq!(CardShare::step(&[(&on, OLD)], &[&next], room, STAY, NOW), ShareStep::Join(next.cell));
    }

    #[test]
    fn an_assembly_of_a_group_is_a_model_clients_call_on_the_card_or_not() {
        use crate::{ClientDeny, Credentials, EntryModels, ModelCatalogue};
        let output = |id: &str, name: &str, mark: Value| {
            json!({"id": id, "upstreamType": "machine", "upstreamModel": name, "upstreamHost": "h", "upstreamPort": 8092,
                   "hostId": "box", "stopped": true, "copyPorts": [], "onDemand": mark})
        };
        let routers = json!([{"outputs": [
            output("mm:a", "sierra-a", json!({"group": "g1", "state": "held"})),
            output("mm:b", "sierra-b", Value::Null),
        ]}]);
        let models = EntryModels::read(Some(&routers), Some(&json!({})), &Credentials::default(), ModelCatalogue::default());
        let names: Vec<&str> = models.models(&ClientDeny::default()).iter().map(|pool| pool.name.as_str()).collect();
        assert_eq!(names, ["sierra-a"], "listed off the card; negative: a stopped model of no group is not");
        assert!(models.pick(&ClientDeny::default(), "sierra-a").is_some(), "and a request names it");
    }

    #[test]
    fn a_mark_reads_as_it_is_written_and_no_other_way() {
        let stopped = AfterFailure { stopped: true, retry_at: None };
        let later = AfterFailure { stopped: false, retry_at: Some(1_700_000_600) };
        for after in [stopped, later] {
            let mark = OnDemandMark { group: "g3f9a02b1".to_string(), state: OnDemandState::Failed("fell".to_string()), after };
            assert_eq!(OnDemandMark::read(&json!({"onDemand": mark.json()})), Some(mark));
        }
        for state in [
            OnDemandState::Open,
            OnDemandState::Held,
            OnDemandState::Failed("no room on GPU 1".to_string()),
            OnDemandState::Off("the on-demand group g3f9a02b1 is off".to_string()),
            OnDemandState::Silent("the machine hotel has not reported".to_string()),
        ] {
            let mark = OnDemandMark { group: "g3f9a02b1".to_string(), state, after: AfterFailure::default() };
            assert_eq!(OnDemandMark::read(&json!({"onDemand": mark.json()})), Some(mark));
        }
        for said in [
            json!({}),
            json!({"onDemand": "open"}),
            json!({"onDemand": {"state": "open"}}),
            json!({"onDemand": {"group": "g1", "state": "parked"}}),
        ] {
            assert_eq!(OnDemandMark::read(&said), None, "negative: {said}");
        }
    }
}
