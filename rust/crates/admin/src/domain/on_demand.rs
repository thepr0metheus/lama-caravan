//! An on-demand group (issue #301, epic #299 «On-demand models», the owner's decisions of 2026-11-29): assemblies of one machine that
//! take its card by turns. Clients see every assembly of a group as a model of its own; one of them runs on the card at a time, and the
//! caravan changes the one that runs when a request for another comes (#302). A group is its machine, its card, its assemblies, and the
//! two figures of its rule of turns, each edited later in the group's window (#304): the slice — how long an assembly keeps the card
//! while another waits, in minutes, 5 by default — and the wait for the same agent's next request between two of its requests, in
//! seconds, 10 by default.
//!
//! A group holds one or two distinct cards. A pair is ordered by the assembly, independently of the group's order.
//!
//! A group is switched on or off (issue #333, the owner's decisions of 2026-11-30): switched on, it takes its cards with its assemblies
//! without waiting for a request, and no assembly of no group starts on them; switched off, it gives them up and its assemblies stop.
//! It is made off, and the operator switches it on (issue #460, the mock-ups of #453).
//!
//! The unit is the assembly — a model with its engine and its settings, a cell `c…` — never a bare model: «именно сборками будем
//! жонглировать». An assembly is in one group at most, a card is in one group at most, and an assembly of a group lands on the group's
//! card alone (`fits`). The room and the time an assembly takes are its last run's (`fleet/server_cells/measure.rs`), never a formula
//! of its engine: a group knows no engine.

use crate::domain::runner::RunCards;
use rules::{AppError, CellId, Coerce};
use serde_json::{Value, json};
use std::ops::RangeInclusive;

/// A group as the controller keeps it, in the admin document's `topology.onDemandGroups`, by its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnDemandGroup {
    /// Its own name: `g` and eight hex digits.
    pub id: String,
    /// The machine it lives on.
    pub host: String,
    /// One or two physical boards on the same host.
    pub cards: Vec<u32>,
    /// Its assemblies, by their cells' ids, in the order they joined.
    pub cells: Vec<String>,
    /// How long an assembly keeps the cards while another of the group waits, in minutes.
    pub slice_minutes: i64,
    /// How long the cards wait for the same agent's next request between two of its requests, in seconds.
    pub wait_seconds: i64,
    /// When it was made, this controller's clock.
    pub created_at: i64,
    /// Whether it is switched on: it holds its cards, and no assembly of no group starts on them (issue #333). False for a group made,
    /// until the operator switches it on (issue #460).
    pub on: bool,
}

impl OnDemandGroup {
    /// The slice by default: the owner's choice of 2026-11-29, by the model of the proxy's journal (Papyrus `caravan-on-demand-models-queue`).
    pub const SLICE_MINUTES: i64 = 5;
    /// The wait for the same agent by default: the next request of an agent comes 0 s after its answer for half of them, 3 s for 90 %.
    pub const WAIT_SECONDS: i64 = 10;
    /// A slice of under a minute changes the assembly between two answers of one agent; over an hour it is no turn.
    const SLICES: RangeInclusive<i64> = 1..=60;
    /// No wait is a rule of its own (the model's «своего не ждать»); over two minutes the cards stand idle for a tool's run.
    const WAITS: RangeInclusive<i64> = 0..=120;
    /// What a group's id starts with: a group is never taken for a cell.
    const LEAD: char = 'g';

    /// Physical boards of the group, in the order chosen by its operator.
    pub fn cards(&self) -> &[u32] {
        &self.cards
    }

    /// How long a resident of its card keeps its place while another of it waits: its slice and its agent's wait, in seconds (issue #744).
    pub fn stay(&self) -> rules::on_demand::Stay {
        rules::on_demand::Stay { slice: (self.slice_minutes * 60) as f64, wait: self.wait_seconds as f64 }
    }

    /// A new group's id, made of four `random` bytes; `None` for fewer than four.
    pub fn fresh_id(random: &[u8]) -> Option<String> {
        CellId::fresh(random).and_then(|cell| cell.strip_prefix('c').map(|hex| format!("{}{hex}", Self::LEAD)))
    }

    /// The slice a request sets: its default where the request names none, else a whole number of minutes in its range.
    pub fn slice_of(said: Option<&Value>) -> Result<i64, AppError> {
        Self::figure(said, "sliceMinutes", Self::SLICE_MINUTES, Self::SLICES)
    }

    /// The wait a request sets: its default where the request names none, else a whole number of seconds in its range.
    pub fn wait_of(said: Option<&Value>) -> Result<i64, AppError> {
        Self::figure(said, "waitSeconds", Self::WAIT_SECONDS, Self::WAITS)
    }

    fn figure(said: Option<&Value>, name: &str, default: i64, range: RangeInclusive<i64>) -> Result<i64, AppError> {
        let Some(said) = said.filter(|said| !said.is_null()) else {
            return Ok(default);
        };
        Self::whole(said).filter(|figure| range.contains(figure)).ok_or_else(|| {
            AppError::new(format!(
                "{name} must be a whole number from {} to {}, not {}",
                range.start(),
                range.end(),
                Coerce::str_of(Some(said))
            ))
        })
    }

    /// A whole number as a form sends one: a JSON number with no fraction, or its digits as text. A flag is no number.
    fn whole(said: &Value) -> Option<i64> {
        match said {
            Value::Number(number) => number.as_i64().or_else(|| {
                number.as_f64().filter(|figure| figure.fract() == 0.0 && figure.abs() < 1e15).map(|figure| figure as i64)
            }),
            Value::String(text) => Coerce::strip(text).parse().ok(),
            _ => None,
        }
    }

    /// The request names one card or a distinct pair.
    pub fn cards_of(said: Option<&Value>) -> Result<Vec<u32>, AppError> {
        let refused = || AppError::new("cards must name the group's card by its number on the board, as [1]");
        let list = said.and_then(Value::as_array).filter(|list| !list.is_empty()).ok_or_else(refused)?;
        let mut cards = Vec::new();
        for card in list {
            let card = Self::whole(card).and_then(|card| u32::try_from(card).ok()).ok_or_else(refused)?;
            if cards.contains(&card) {
                return Err(AppError::new(format!("cards names GPU {card} twice")));
            }
            cards.push(card);
        }
        if cards.len() > 2 {
            return Err(AppError::new("choose one or two cards for the group"));
        }
        Ok(cards)
    }

    /// A malformed record never silently gives up one of the boards it names.
    pub fn read(id: &str, kept: &Value) -> Result<Self, String> {
        let (host, cells) = Self::named(kept)?;
        let cards: Option<Vec<u32>> = kept
            .get("cards")
            .and_then(Value::as_array)
            .map(|cards| cards.iter().map(|card| card.as_u64().and_then(|card| u32::try_from(card).ok())).collect())
            .and_then(|cards| cards);
        let cards = match cards {
            Some(cards) if matches!(cards.as_slice(), [_]) || matches!(cards.as_slice(),[a,b] if a!=b) => cards,
            Some(cards) if cards.len() > 1 => return Err(format!("invalid group cards: {}", Self::words_of(&cards))),
            _ => return Err("its card does not read".to_string()),
        };
        let figure = |key: &str| kept.get(key).and_then(Value::as_i64);
        let (Some(slice_minutes), Some(wait_seconds)) = (figure("sliceMinutes"), figure("waitSeconds")) else {
            return Err("its slice or its wait does not read".to_string());
        };
        // absent-ok: a group kept with no moment of its making was made before anybody said one.
        let created_at = figure("createdAt").unwrap_or(0);
        // absent-ok: a group kept before issue #333 had no switch: off for the moment until the switch's first pass, which switches it as
        // if it were made then (`OnDemandGroups::settle_unswitched`) — and starts nothing meanwhile.
        let on = kept.get("on").and_then(Value::as_bool).unwrap_or(false);
        Ok(Self { id: id.to_string(), host, cards, cells, slice_minutes, wait_seconds, created_at, on })
    }

    /// The machine and the assemblies a kept record names, read apart from the rest of it: what that machine's shelf was told to hold for
    /// the group (issue #303), and is told to let go when the record goes — a record that does not read as a group, as one of three cards,
    /// names them all the same. What does not read of them, in words.
    pub fn named(kept: &Value) -> Result<(String, Vec<String>), String> {
        let host = Coerce::stripped(kept.get("hostId"));
        if host.is_empty() {
            return Err("it names no machine".to_string());
        }
        let cells = kept.get("cellIds").and_then(Value::as_array).map(|cells| cells.iter().map(CellId::read).collect());
        let Some(Some(cells)) = cells else {
            return Err("its assemblies do not read".to_string());
        };
        Ok((host, cells))
    }

    /// Whether the record `kept` is of a group kept before issue #333, which says no switch (`OnDemandGroups::settle_unswitched`).
    pub fn unswitched(kept: &Value) -> bool {
        kept.get("on").is_none()
    }

    /// The group as the document keeps it, its cards as a list: of one, or of two.
    pub fn json(&self) -> Value {
        json!({
            "id": self.id, "hostId": self.host, "cards": self.cards(), "cellIds": self.cells,
            "sliceMinutes": self.slice_minutes, "waitSeconds": self.wait_seconds, "createdAt": self.created_at, "on": self.on,
        })
    }

    /// What a request to an assembly of the group hears while it is switched off (issue #333): it waits for nothing.
    pub fn off_words(&self) -> String {
        format!("the on-demand group {} is off: its assemblies take no card until it is switched on", self.id)
    }

    /// Cards in words: `GPU 1`, `GPU 0, 1`.
    pub fn words_of(cards: &[u32]) -> String {
        format!("GPU {}", cards.iter().map(u32::to_string).collect::<Vec<_>>().join(", "))
    }

    /// Whether the assembly named `cell`, which lands on `placed` on a machine of `machine` cards, may be one of this group: every card it
    /// touches is the group's. The refusal otherwise, 409: where it lands and what the group holds, in words and under the key a page
    /// says them by (issue #454: the transfer of an assembly is refused before it is dropped, in the page's six languages).
    pub fn fits(&self, cell: &str, placed: &RunCards, machine: &[u32]) -> Result<(), AppError> {
        let holds = Self::words_of(self.cards());
        let refused = |words: String, key: &'static str, mut params: Vec<(&'static str, String)>| {
            params.extend([("cell", cell.to_string()), ("holds", holds.clone())]);
            Err(AppError::with_status(words, 409).said(key, params))
        };
        let touched = match placed.on(machine) {
            None => {
                let words = format!(
                    "which card {cell} runs on its settings do not say: pin it to a card in its ENV, CUDA_VISIBLE_DEVICES — the group holds {holds}"
                );
                return refused(words, "onDemandJoinUnsaid", Vec::new());
            }
            Some(touched) if touched.is_empty() => {
                let words = format!("{cell} runs on the processor, on no card: the group holds {holds}");
                return refused(words, "onDemandJoinProcessor", Vec::new());
            }
            Some(touched) => touched,
        };
        if touched.iter().all(|card| self.cards().contains(card)) {
            return Ok(());
        }
        let runs = Self::words_of(&touched);
        match placed {
            RunCards::Every => refused(
                format!("{cell} runs on every card of its machine, {runs}: its settings name none — the group holds {holds}"),
                "onDemandJoinEvery",
                vec![("runs", runs)],
            ),
            _ => refused(
                format!("{cell} runs on {runs}, the group holds {holds}"),
                "onDemandJoinCard",
                vec![("runs", runs.clone())],
            ),
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    fn group(card: u32) -> OnDemandGroup {
        OnDemandGroup {
            id: "g0a1b2c3d".to_string(),
            host: "hotel".to_string(),
            cards: vec![card],
            cells: Vec::new(),
            slice_minutes: OnDemandGroup::SLICE_MINUTES,
            wait_seconds: OnDemandGroup::WAIT_SECONDS,
            created_at: 1_000,
            on: true,
        }
    }

    /// The words of a refusal of `fits`, its key, and its params.
    fn unfit(said: Result<(), AppError>) -> (String, &'static str, Value) {
        let error = said.unwrap_err();
        let key = error.said.as_ref().map_or("", |said| said.key);
        (error.message.clone(), key, error.answer()["params"].clone())
    }

    #[test]
    fn an_assembly_fits_a_group_only_on_the_group_s_card() {
        let (on_one, machine) = (group(1), [0, 1]);
        assert_eq!(on_one.fits("cbb38981c", &RunCards::Named(vec![1]), &machine), Ok(()));
        assert_eq!(
            unfit(on_one.fits("c110e3740", &RunCards::Named(vec![0]), &machine)),
            (
                "c110e3740 runs on GPU 0, the group holds GPU 1".to_string(),
                "onDemandJoinCard",
                json!({"cell": "c110e3740", "runs": "GPU 0", "holds": "GPU 1"})
            ),
            "negative: another card, in words and under the key a page says them by (issue #454)"
        );
        assert_eq!(
            unfit(on_one.fits("c110e3740", &RunCards::Named(vec![0, 1]), &machine)).0,
            "c110e3740 runs on GPU 0, 1, the group holds GPU 1",
            "negative: the group's card and another"
        );
        assert_eq!(
            unfit(on_one.fits("c110e3740", &RunCards::Every, &machine)).0,
            "c110e3740 runs on every card of its machine, GPU 0, 1: its settings name none — the group holds GPU 1",
            "negative: every card of a machine of two"
        );
        assert_eq!(on_one.fits("c110e3740", &RunCards::Every, &[1]), Ok(()), "every card of a machine of one is the group's one");
        let processor = unfit(on_one.fits("c1", &RunCards::Processor, &machine));
        assert!(processor.0.contains("processor") && processor.1 == "onDemandJoinProcessor", "negative: no card: {processor:?}");
        let unsaid = unfit(on_one.fits("c1", &RunCards::Unsaid, &machine));
        assert!(unsaid.0.contains("do not say") && unsaid.1 == "onDemandJoinUnsaid", "negative: unsaid: {unsaid:?}");
    }

    #[test]
    fn the_figures_take_their_defaults_and_their_ranges() {
        assert_eq!(OnDemandGroup::slice_of(None).unwrap(), 5);
        assert_eq!(OnDemandGroup::wait_of(Some(&Value::Null)).unwrap(), 10);
        assert_eq!(OnDemandGroup::slice_of(Some(&json!(10))).unwrap(), 10);
        assert_eq!(OnDemandGroup::slice_of(Some(&json!("15"))).unwrap(), 15, "the digits a form sends");
        assert_eq!(OnDemandGroup::wait_of(Some(&json!(0))).unwrap(), 0, "no wait is a rule of its own");
        assert_eq!(OnDemandGroup::wait_of(Some(&json!(30.0))).unwrap(), 30);
        for (said, why) in
            [(json!(0), "no slice"), (json!(61), "over an hour"), (json!(2.5), "a fraction"), (json!(true), "a flag")]
        {
            assert!(OnDemandGroup::slice_of(Some(&said)).is_err(), "negative: {why}");
        }
        assert_eq!(
            OnDemandGroup::wait_of(Some(&json!(-1))).unwrap_err().message,
            "waitSeconds must be a whole number from 0 to 120, not -1"
        );
    }

    #[test]
    fn groups_take_a_single_or_an_ordered_pair() {
        assert_eq!(OnDemandGroup::cards_of(Some(&json!([1]))).unwrap(), [1]);
        assert_eq!(OnDemandGroup::cards_of(Some(&json!(["0"]))).unwrap(), [0], "the digits a form sends");
        for said in [json!([]), json!(1), json!([-1]), json!(["x"]), Value::Null] {
            assert!(OnDemandGroup::cards_of(Some(&said)).is_err(), "negative: {said}");
        }
        assert_eq!(OnDemandGroup::cards_of(Some(&json!([1, 1]))).unwrap_err().message, "cards names GPU 1 twice");
        assert_eq!(OnDemandGroup::cards_of(Some(&json!([1, "0"]))).unwrap(), [1, 0]);
        assert!(OnDemandGroup::cards_of(Some(&json!([0, 1, 2]))).is_err());
    }

    #[test]
    fn a_group_reads_back_as_it_is_kept_and_a_broken_one_says_why() {
        let mut kept = group(1);
        kept.cells = vec!["cbb38981c".to_string(), "cb927c2fa".to_string(), "c110e3740".to_string()];
        assert_eq!(OnDemandGroup::read(&kept.id, &kept.json()), Ok(kept.clone()));
        assert_eq!(OnDemandGroup::fresh_id(&[0x3f, 0x9a, 0x02, 0xb1]), Some("g3f9a02b1".to_string()));
        assert_eq!(
            OnDemandGroup::fresh_id(&[0xcc, 0, 0, 1]),
            Some("gcc000001".to_string()),
            "negative: a hex c is no lead to take off"
        );
        assert_eq!(kept.json()["cards"], json!([1]), "the document keeps the card as a list of one, the shape of before #454");
        let mut broken = kept.json();
        broken["cellIds"] = json!(["cbb38981c", "x y"]);
        assert_eq!(OnDemandGroup::read(&kept.id, &broken), Err("its assemblies do not read".to_string()));
        broken["cellIds"] = json!([]);
        broken["cards"] = json!([]);
        assert_eq!(
            OnDemandGroup::read(&kept.id, &broken),
            Err("its card does not read".to_string()),
            "negative: a group of no card"
        );
        assert!(OnDemandGroup::read(&kept.id, &json!({"cards": [1]})).is_err(), "negative: a group of no machine");
        let mut two = kept.json();
        two["cards"] = json!([0, 1]);
        assert_eq!(OnDemandGroup::read(&kept.id, &two).unwrap().cards(), [0, 1]);
        assert_eq!(
            OnDemandGroup::named(&two),
            Ok(("hotel".to_string(), kept.cells.clone())),
            "it names its machine and its assemblies all the same: their copies are let go with it"
        );
        let mut before = kept.json();
        Coerce::take(&mut before, "on");
        assert_eq!(
            OnDemandGroup::read(&kept.id, &before).map(|group| group.on),
            Ok(false),
            "a group kept before the switch reads off until the switch settles it"
        );
        assert!(OnDemandGroup::unswitched(&before) && !OnDemandGroup::unswitched(&kept.json()));
    }
}
