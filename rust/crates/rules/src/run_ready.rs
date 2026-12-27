//! What a cell's run took to get ready (issue #301, epic #299 «On-demand models»): the seconds from the launch of its process to its
//! first healthy answer, and the memory of each card and of the machine its processes held at that answer. The scout that launched the
//! run measures it and says it in the run's view (`ready`); the controller keeps the last one with the assembly, and an on-demand
//! group plans by it — the room and the time an assembly takes come from its last run, never from a formula of its engine. One shape for
//! both programs: what one says, the other reads by the same rule.
//!
//! Absence is said, never drawn as a figure: a card the scout could not read is no `vramMiB` at all (`null`), which is not an empty
//! list — an empty list is a run read to hold nothing on any card; a machine whose `ps` did not answer has no `ramMiB`, which is not 0.

use crate::coerce::Coerce;
use serde_json::{Value, json};

/// The measurement of one run at its first healthy answer.
#[derive(Debug, Clone, PartialEq)]
pub struct RunReady {
    /// The moment of that answer, epoch seconds of the scout's clock.
    pub at: i64,
    /// Seconds from the launch of its process to that answer.
    pub health_seconds: f64,
    /// What its processes held on each card then, `(the board's number of the card, MiB)`, in the order of the numbers; none where the
    /// cards could not be read. Where that look named no card and a later one did, what that one named: the same measurement, said again.
    pub vram_mib: Option<Vec<(i64, i64)>>,
    /// What its processes held of the machine's memory then, MiB (their resident memory, as `ps` says it); none where `ps` did not answer.
    pub ram_mib: Option<i64>,
}

impl RunReady {
    /// How long a start may take, seconds: one that has not answered its health in this long has failed, and a run that stands without an answer for longer is
    /// no load. A first start may copy its model to the shelf first.
    pub const START_LIMIT_SEC: i64 = 45 * 60;
    /// The most cards a measurement names: a machine has a few, and a list longer than this is no machine's.
    const MOST_CARDS: usize = 16;

    /// The measurement as both programs say it: `{at, healthSeconds, vramMiB: [{card, mib}] | null, ramMiB | null}`.
    pub fn json(&self) -> Value {
        let cards = self
            .vram_mib
            .as_ref()
            .map(|cards| cards.iter().map(|(card, mib)| json!({"card": card, "mib": mib})).collect::<Vec<Value>>());
        json!({
            "at": self.at,
            "healthSeconds": Coerce::rounded(self.health_seconds, 1),
            "vramMiB": cards,
            "ramMiB": self.ram_mib,
        })
    }

    /// A measurement as another program said it; `None` for what is no measurement: no moment, no seconds, a figure that is no count, a
    /// list of cards that does not read. A list that does not read is not taken in part: half a reading of the cards would draw the
    /// other half as empty.
    pub fn read(said: &Value) -> Option<Self> {
        let at = said.get("at").and_then(Value::as_i64).filter(|at| *at >= 0)?;
        let health_seconds =
            said.get("healthSeconds").and_then(Value::as_f64).filter(|seconds| seconds.is_finite() && *seconds >= 0.0)?;
        let vram_mib = match said.get("vramMiB") {
            None | Some(Value::Null) => None,
            Some(Value::Array(cards)) if cards.len() <= Self::MOST_CARDS => Some(Self::cards(cards)?),
            Some(_) => return None,
        };
        let ram_mib = match said.get("ramMiB") {
            None | Some(Value::Null) => None,
            Some(figure) => Some(Self::count(figure)?),
        };
        Some(Self { at, health_seconds, vram_mib, ram_mib })
    }

    fn cards(cards: &[Value]) -> Option<Vec<(i64, i64)>> {
        let mut read: Vec<(i64, i64)> = cards
            .iter()
            .map(|card| Some((Self::count(card.get("card")?)?, Self::count(card.get("mib")?)?)))
            .collect::<Option<_>>()?;
        read.sort_unstable();
        let before = read.len();
        read.dedup_by_key(|(card, _)| *card);
        (read.len() == before).then_some(read)
    }

    fn count(figure: &Value) -> Option<i64> {
        figure.as_i64().filter(|count| *count >= 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_measurement_reads_as_it_is_said() {
        let run = RunReady { at: 1_795_000_000, health_seconds: 42.63, vram_mib: Some(vec![(1, 32_412)]), ram_mib: Some(45_056) };
        assert_eq!(
            run.json(),
            json!({"at": 1_795_000_000, "healthSeconds": 42.6, "vramMiB": [{"card": 1, "mib": 32_412}], "ramMiB": 45_056})
        );
        let back = RunReady::read(&run.json()).unwrap();
        assert_eq!((back.at, back.vram_mib, back.ram_mib), (run.at, run.vram_mib.clone(), run.ram_mib));
        assert_eq!(back.health_seconds, 42.6, "a tenth of a second is what is said");
        let unread = RunReady { vram_mib: None, ram_mib: None, ..run.clone() };
        assert_eq!(unread.json()["vramMiB"], Value::Null, "cards not read are said as none");
        assert_eq!(RunReady::read(&unread.json()).map(|back| (back.vram_mib, back.ram_mib)), Some((None, None)));
        let empty = RunReady { vram_mib: Some(Vec::new()), ..run };
        assert_eq!(
            RunReady::read(&empty.json()).and_then(|back| back.vram_mib),
            Some(Vec::new()),
            "negative: read and empty is a run that held nothing on any card, not a reading that did not come"
        );
    }

    #[test]
    fn what_is_no_measurement_is_not_read_as_one() {
        let good = json!({"at": 5, "healthSeconds": 3.5, "vramMiB": [{"card": 0, "mib": 1}], "ramMiB": 2});
        assert!(RunReady::read(&good).is_some());
        for (said, why) in [
            (json!({"healthSeconds": 3.5}), "no moment"),
            (json!({"at": 5}), "no seconds"),
            (json!({"at": -1, "healthSeconds": 3.5}), "a moment before the epoch"),
            (json!({"at": 5, "healthSeconds": -0.5}), "seconds before the launch"),
            (json!({"at": 5, "healthSeconds": "3"}), "seconds that are no number"),
            (json!({"at": 5, "healthSeconds": 3, "ramMiB": -4}), "a memory below nothing"),
            (json!({"at": 5, "healthSeconds": 3, "ramMiB": 2.5}), "a memory that is no count"),
            (json!({"at": 5, "healthSeconds": 3, "vramMiB": {"0": 1}}), "cards that are no list"),
            (json!({"at": 5, "healthSeconds": 3, "vramMiB": [{"card": 0}]}), "a card of no figure"),
            (json!({"at": 5, "healthSeconds": 3, "vramMiB": [{"card": 0, "mib": 1}, {"card": 0, "mib": 2}]}), "one card twice"),
            (json!("ready"), "no object"),
        ] {
            assert_eq!(RunReady::read(&said), None, "negative: {why}");
        }
        let many: Vec<Value> = (0..17).map(|card| json!({"card": card, "mib": 1})).collect();
        assert_eq!(
            RunReady::read(&json!({"at": 5, "healthSeconds": 3, "vramMiB": many})),
            None,
            "negative: no machine's list of cards"
        );
    }
}
