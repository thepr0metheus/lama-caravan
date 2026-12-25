//! The last refusal of an assembly's start (issue #346), kept with the assembly so its row on the machine's page can say why it does not
//! stand. Before it, the refusal of the start rule of on-demand groups (`onDemandStartHeld` and its kin, issue #333) lived in one popup
//! line: a few seconds later the operator saw an assembly that did not run and no reason, and the page had nowhere to read one from.
//!
//! The record is the refusal's own answer — `{error, key, params}` as `AppError::answer` says it, the key and its params where the refusal
//! carries them — and `at`, the controller's moment of the refusal. It lives in the assembly's slot, in the admin document, beside its
//! config as `setProvenance` and `runs` do: it outlives a restart of the controller, and there is one per assembly, never a list. A new
//! refusal replaces it; a run of the assembly heard to begin erases it (`AssemblyRuns::follow`) — whoever started it, the board, the
//! group's switch or the machine's own watchdog; and the assembly deleted takes it along. Switching the group off does not
//! erase it: the record says what was refused and when, and the page reads the group's state beside it.

use rules::{AppError, Coerce};
use serde_json::Value;

/// The last refusal of an assembly's start.
pub struct StartRefusal;

impl StartRefusal {
    /// The key of the record in a slot, and of the board's server rows.
    pub const FIELD: &'static str = "startRefusal";

    /// Keeps `error` in `slot` as its last refusal, at `now` (epoch seconds, the controller's one clock), in place of the one before.
    /// A slot that is no map keeps nothing: there is no assembly to say it of.
    pub fn keep(slot: &mut Value, error: &AppError, now: i64) {
        if !slot.is_object() {
            return;
        }
        let mut record = error.answer();
        Coerce::put(&mut record, "at", now.into());
        Coerce::put(slot, Self::FIELD, record);
    }

    /// The record erased: a run of the assembly began. Whether there was one — a report that changes nothing writes nothing.
    pub fn erase(slot: &mut Value) -> bool {
        slot.as_object_mut().and_then(|fields| fields.shift_remove(Self::FIELD)).is_some()
    }

    /// The record a slot keeps, as the board reads it: null when it keeps none — absence named, not a guess.
    pub fn kept(slot: Option<&Value>) -> Value {
        if let Some(slot) = slot
            && let Some(error) = super::server_cells::KeptCells::refusal(slot)
        {
            let mut answer = error.answer();
            if let Some(at) =
                slot.get(super::server_cells::KeptCells::REFUSED).and_then(|record| record.get("at")).filter(|at| at.is_number())
            {
                Coerce::put(&mut answer, "at", at.clone());
            }
            if let Some(version) = super::server_cells::KeptCells::version(slot) {
                Coerce::put(&mut answer, "version", version.into());
            }
            return answer;
        }
        slot.and_then(|slot| slot.get(Self::FIELD)).filter(|said| said.is_object()).cloned().unwrap_or(Value::Null)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_refusal_is_kept_with_its_key_its_params_and_its_moment_and_the_next_replaces_it() {
        let mut slot = json!({"hostId": "hotel", "config": {}});
        assert_eq!(StartRefusal::kept(Some(&slot)), Value::Null, "negative: a slot that kept none says null");
        let held = AppError::with_status("c1 would start on GPU 1", 409)
            .said("onDemandStartHeld", [("cell", "c1"), ("cards", "GPU 1"), ("group", "g1a2b3c4d")]);
        StartRefusal::keep(&mut slot, &held, 1_000);
        assert_eq!(
            StartRefusal::kept(Some(&slot)),
            json!({"error": "c1 would start on GPU 1", "key": "onDemandStartHeld",
                   "params": {"cell": "c1", "cards": "GPU 1", "group": "g1a2b3c4d"}, "at": 1_000})
        );
        let off = AppError::with_status("the group is off", 409)
            .said("onDemandStartGroupOff", [("cell", "c1"), ("group", "g1a2b3c4d")]);
        StartRefusal::keep(&mut slot, &off, 1_005);
        assert_eq!(StartRefusal::kept(Some(&slot))["key"], "onDemandStartGroupOff", "the second refusal replaces the first");
        assert_eq!(StartRefusal::kept(Some(&slot))["at"], 1_005);
        assert_eq!(slot["config"], json!({}), "the config is not touched");
        assert!(StartRefusal::erase(&mut slot), "a run began: the record goes");
        assert_eq!(StartRefusal::kept(Some(&slot)), Value::Null);
        assert!(!StartRefusal::erase(&mut slot), "negative: nothing to erase is no change");
    }

    #[test]
    fn a_refusal_of_no_key_is_kept_in_its_words_and_no_slot_keeps_nothing() {
        let mut slot = json!({});
        StartRefusal::keep(&mut slot, &AppError::with_status("no room", 409), 7);
        assert_eq!(
            StartRefusal::kept(Some(&slot)),
            json!({"error": "no room", "at": 7}),
            "the words alone, as the answer said them"
        );
        let mut gone = Value::Null;
        StartRefusal::keep(&mut gone, &AppError::new("x"), 7);
        assert_eq!(gone, Value::Null, "negative: no slot, nothing kept");
        assert_eq!(StartRefusal::kept(None), Value::Null);
        assert_eq!(
            StartRefusal::kept(Some(&json!({"startRefusal": "a word"}))),
            Value::Null,
            "negative: a record of no map is none"
        );
    }
}
