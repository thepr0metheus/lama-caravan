//! On-demand models: what the controller marks on an assembly's output, and how a group's assemblies share its card.
//!
//! The mark (`OnDemandMark`) is the one word the two programs share about a swap: the controller writes it on the output (`onDemand`),
//! the proxy reads it. `open` — the assembly is on the card and takes requests; `held` — it is not on the card, or it is giving the card
//! up, and a new request waits in its queue instead of being refused; `failed` — its start failed, and the requests that wait for it
//! hear why; `off` — its group is switched off (issue #333): a request hears why at once, for nothing comes onto the cards until an
//! operator switches the group on. `CardShare` weighs one more assembly against the room left on the card and the machine (issue
//! #468). If there is too little room, a resident can give up its place after its minimum stay, with no answers or requests waiting.

use crate::coerce::Coerce;
use serde_json::{Value, json};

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
}

/// The controller's mark on the output of an assembly of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnDemandMark {
    /// The group's id.
    pub group: String,
    /// What a request finds there now.
    pub state: OnDemandState,
}

impl OnDemandMark {
    /// The field of an output that carries it.
    pub const FIELD: &'static str = "onDemand";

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
            _ => return None,
        };
        (!group.is_empty()).then_some(Self { group, state })
    }

    /// The mark as an output carries it.
    pub fn json(&self) -> Value {
        match &self.state {
            OnDemandState::Open => json!({"group": self.group, "state": "open"}),
            OnDemandState::Held => json!({"group": self.group, "state": "held"}),
            OnDemandState::Failed(why) => json!({"group": self.group, "state": "failed", "why": why}),
            OnDemandState::Off(why) => json!({"group": self.group, "state": "off", "why": why}),
        }
    }
}

/// Why the assembly on the card gives it up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YieldWhy {
    /// An idle resident gives up its place because the waiting assembly needs more memory.
    NoRoom,
}

impl YieldWhy {
    /// The reason code the group's wait exposes to the page.
    pub fn code(self) -> &'static str {
        match self {
            Self::NoRoom => "no-room",
        }
    }
}

/// Memory available for a start, or required by one, in MiB. Each figure can be unknown independently.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Room {
    /// Memory of the GPU.
    pub card: Option<f64>,
    /// Memory of the machine.
    pub ram: Option<f64>,
}

/// Which memory a measured start exceeds, with its need and the space left in MiB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoomShortage {
    /// The card has too little memory.
    Card {
        /// What the last run held.
        need: f64,
        /// The memory available on the card.
        left: f64,
    },
    /// The machine has too little memory.
    Ram {
        /// What the last run held.
        need: f64,
        /// What the machine leaves after its reserve.
        left: f64,
    },
}

impl Room {
    /// The measured shortage, checking RAM first so its existing refusal keeps its words.
    pub fn shortage(self, need: Self) -> Option<RoomShortage> {
        let short = |left: Option<f64>, need: Option<f64>| left.zip(need).filter(|(left, need)| left < need);
        if let Some((left, need)) = short(self.ram, need.ram) {
            return Some(RoomShortage::Ram { need, left });
        }
        short(self.card, need.card).map(|(left, need)| RoomShortage::Card { need, left })
    }

    /// Whether a start fits all the measured pairs. None where no pair was measured.
    pub fn takes(&self, card_need: Option<f64>, ram_need: Option<f64>) -> Option<bool> {
        let weighed = self.card.zip(card_need).is_some() || self.ram.zip(ram_need).is_some();
        weighed.then(|| self.shortage(Self { card: card_need, ram: ram_need }).is_none())
    }

    /// The room after a stop. An unknown amount freed adds nothing known to a measured figure.
    pub fn freed(&self, card_held: Option<f64>, ram_held: Option<f64>) -> Self {
        let add = |left: Option<f64>, back: Option<f64>| left.map(|left| back.map_or(left, |back| left + back));
        Self { card: add(self.card, card_held), ram: add(self.ram, ram_held) }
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
}

impl ShareFacts {
    /// Rank idle residents by their last answer, or arrival when the proxy has no recent answer for them.
    fn idle_since(&self, since: f64, slice: f64, now: f64) -> Option<f64> {
        let idle = self.running == 0 && self.waiting_since.is_none();
        let measured = self.card_mib.is_some() || self.ram_mib.is_some();
        (idle && measured && now - since >= slice).then_some(self.last_done.unwrap_or(since))
    }
}

/// What the card does for the next assembly in line.
#[derive(Debug, Clone, PartialEq)]
pub enum ShareStep {
    /// There is room to start it beside the other assemblies.
    Join(String),
    /// An idle assembly gives up its place so the next one can start.
    MakeRoom {
        /// The resident that stops.
        from: String,
        /// The waiting assembly that starts.
        to: String,
    },
    /// Nothing waits, or the next assembly must keep waiting.
    Keep,
}

/// The rule for sharing a group's card among its assemblies.
pub struct CardShare;

impl CardShare {
    /// Each standing assembly comes with its time of arrival. The waiting assemblies are ordered by oldest request first.
    /// The slice is the minimum stay before displacement, in seconds on the same clock as `now` and the request times.
    pub fn step(standing: &[(&ShareFacts, f64)], waiting: &[&ShareFacts], room: Room, slice: f64, now: f64) -> ShareStep {
        let Some(next) = waiting.first() else {
            return ShareStep::Keep;
        };
        if room.takes(next.card_mib, next.ram_mib) != Some(false) {
            return ShareStep::Join(next.cell.clone());
        }
        let victim = standing.iter().filter_map(|(on, since)| Some((*on, *since, on.idle_since(*since, slice, now)?))).min_by(
            |(a, a_since, a_done), (b, b_since, b_done)| {
                a_done.total_cmp(b_done).then_with(|| a_since.total_cmp(b_since)).then_with(|| a.cell.cmp(&b.cell))
            },
        );
        match victim {
            Some((on, _, _)) if room.freed(on.card_mib, on.ram_mib).takes(next.card_mib, next.ram_mib) == Some(true) => {
                ShareStep::MakeRoom { from: on.cell.clone(), to: next.cell.clone() }
            }
            _ => ShareStep::Keep,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLICE: f64 = 300.0;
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
        ShareFacts { cell: cell.to_string(), running, waiting_since, last_done, card_mib, ram_mib: None }
    }

    fn waiting() -> ShareFacts {
        share("next", 0, Some(980.0), None, Some(8_192.0))
    }

    fn resident(cell: &str, last_done: f64) -> ShareFacts {
        share(cell, 0, None, Some(last_done), Some(8_192.0))
    }

    fn makes_room(cell: &str) -> ShareStep {
        ShareStep::MakeRoom { from: cell.to_string(), to: "next".to_string() }
    }

    #[test]
    fn the_card_takes_the_next_while_it_fits() {
        let on = resident("a", 800.0);
        let first = waiting();
        let second = share("second", 0, Some(990.0), None, Some(1_024.0));
        let room = Room { card: Some(8_192.0), ram: None };
        assert_eq!(
            CardShare::step(&[(&on, OLD)], &[&first, &second], room, SLICE, NOW),
            ShareStep::Join(first.cell),
            "equal to the space left fits, and the oldest request goes first"
        );
    }

    #[test]
    fn an_unmeasured_start_is_not_refused_a_place() {
        let next = share("next", 0, Some(980.0), None, None);
        assert_eq!(CardShare::step(&[], &[&next], TIGHT, SLICE, NOW), ShareStep::Join(next.cell));
    }

    #[test]
    fn no_said_room_is_no_refusal() {
        let next = waiting();
        assert_eq!(CardShare::step(&[], &[&next], Room::default(), SLICE, NOW), ShareStep::Join(next.cell));
    }

    #[test]
    fn the_one_that_answered_last_keeps_its_place() {
        let recent = resident("a", 900.0);
        let older = resident("c", 800.0);
        assert_eq!(CardShare::step(&[(&recent, OLD), (&older, OLD)], &[&waiting()], TIGHT, SLICE, NOW), makes_room("c"));
    }

    #[test]
    fn an_assembly_with_answers_or_a_queue_is_not_the_victim() {
        let next = waiting();
        let on = resident("on", 800.0);
        for busy in [ShareFacts { running: 1, ..on.clone() }, ShareFacts { waiting_since: Some(999.0), ..on }] {
            assert_eq!(CardShare::step(&[(&busy, OLD)], &[&next], TIGHT, SLICE, NOW), ShareStep::Keep);
        }
    }

    #[test]
    fn a_start_younger_than_the_slice_keeps_its_place() {
        let on = resident("on", 800.0);
        assert_eq!(CardShare::step(&[(&on, NOW - SLICE + 0.1)], &[&waiting()], TIGHT, SLICE, NOW), ShareStep::Keep);
    }

    #[test]
    fn the_share_rule_uses_the_slice_only_as_a_minimum() {
        let busy = ShareFacts { running: 1, ..resident("on", 800.0) };
        let quiet = resident("on", 800.0);
        let next = waiting();
        for since in [NOW - SLICE, NOW - SLICE - 100.0] {
            assert_eq!(CardShare::step(&[(&quiet, since)], &[&next], TIGHT, SLICE, NOW), makes_room("on"));
            assert_eq!(CardShare::step(&[(&busy, since)], &[&next], TIGHT, SLICE, NOW), ShareStep::Keep);
            assert_eq!(
                CardShare::step(&[(&quiet, since)], &[&next], Room { card: Some(20_000.0), ram: None }, SLICE, NOW),
                ShareStep::Join("next".to_string())
            );
        }
    }

    #[test]
    fn an_unmeasured_assembly_is_never_the_victim() {
        for done in [None, Some(800.0)] {
            let unknown = share("on", 0, None, done, None);
            assert_eq!(CardShare::step(&[(&unknown, OLD)], &[&waiting()], TIGHT, SLICE, NOW), ShareStep::Keep);
        }
    }

    #[test]
    fn a_measured_resident_without_recent_answers_yields_only_when_idle_after_its_slice() {
        let on = share("on", 0, None, None, Some(31_666.0));
        let next = share("next", 0, Some(734.0), None, Some(21_342.0));
        let room = Room { card: Some(462.0), ram: None };
        let since = NOW - SLICE;
        let step = |cell: &ShareFacts, now| CardShare::step(&[(cell, since)], &[&next], room, SLICE, now);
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
            assert_eq!(CardShare::step(&standing, &[&waiting()], TIGHT, SLICE, NOW), makes_room(expected));
        }
    }

    #[test]
    fn freeing_the_place_must_be_enough() {
        let too_small = share("on", 0, None, Some(800.0), Some(1_024.0));
        assert_eq!(CardShare::step(&[(&too_small, OLD)], &[&waiting()], TIGHT, SLICE, NOW), ShareStep::Keep);
    }

    #[test]
    fn an_equal_share_is_decided_the_same_way() {
        let d = resident("d", 800.0);
        let b = resident("b", 800.0);
        let next = waiting();
        for standing in [[(&d, OLD), (&b, OLD)], [(&b, OLD), (&d, OLD)]] {
            assert_eq!(CardShare::step(&standing, &[&next], TIGHT, SLICE, NOW), makes_room("b"));
        }
        assert_eq!(CardShare::step(&[(&b, OLD + 1.0), (&d, OLD)], &[&next], TIGHT, SLICE, NOW), makes_room("d"));
    }

    #[test]
    fn nobody_waits_nothing_changes() {
        assert_eq!(CardShare::step(&[(&resident("on", 800.0), OLD)], &[], TIGHT, SLICE, NOW), ShareStep::Keep);
    }

    #[test]
    fn the_card_and_the_machine_are_weighed_separately() {
        let next = ShareFacts { ram_mib: Some(20_480.0), ..waiting() };
        let on = ShareFacts { ram_mib: Some(4_096.0), ..resident("on", 800.0) };
        let room = Room { card: Some(16_384.0), ram: Some(12_288.0) };
        assert_eq!(
            CardShare::step(&[(&on, OLD)], &[&next], room, SLICE, NOW),
            ShareStep::Keep,
            "the card is large enough, but even with the resident gone the machine has only 16 GiB for a 20 GiB start"
        );
        let room = Room { ram: Some(16_384.0), ..room };
        assert_eq!(CardShare::step(&[(&on, OLD)], &[&next], room, SLICE, NOW), makes_room("on"));
        let room = Room { ram: None, ..room };
        assert_eq!(CardShare::step(&[(&on, OLD)], &[&next], room, SLICE, NOW), ShareStep::Join(next.cell));
    }

    #[test]
    fn the_room_grows_by_what_a_stopped_assembly_held() {
        let room = Room { card: Some(1_024.0), ram: Some(4_096.0) };
        assert_eq!(room.freed(Some(8_192.0), Some(2_048.0)), Room { card: Some(9_216.0), ram: Some(6_144.0) });
        assert_eq!(room.freed(Some(8_192.0), None), Room { card: Some(9_216.0), ram: Some(4_096.0) });
        assert_eq!(Room::default().freed(Some(8_192.0), Some(2_048.0)), Room::default());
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
        for state in [
            OnDemandState::Open,
            OnDemandState::Held,
            OnDemandState::Failed("no room on GPU 1".to_string()),
            OnDemandState::Off("the on-demand group g3f9a02b1 is off".to_string()),
        ] {
            let mark = OnDemandMark { group: "g3f9a02b1".to_string(), state };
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
