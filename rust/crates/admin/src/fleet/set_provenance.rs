//! The last set a cell was launched from (issue #205, the owner's variant B of 2026-11-20): the cell record's metadata beside
//! its config — `{id, name, takenAt}` — never a launch field. A config's fields are what the engine runs: the command, the ENV
//! and the assembly rule (`contract/assembly.json`) read them, and a mark among them would be a setting — two saves of one
//! assembly from two sets would read as two assemblies. Beside the config, as `cacheModels` and `note` are, it is none of
//! those: it names where the launch was taken from, and nothing runs with it.
//!
//! Only the last set is kept (the owner's word): a launch from another set overwrites the mark; a launch not from a set keeps
//! the one already there — the memory is of the last set launched from, and a plain restart does not erase it. The set's id is
//! the fact; the name is kept as it was at the taking, and the board reads the live set's own name by the id, so a rename
//! survives. A set deleted leaves the mark unreadable by id: the board then says nothing of the set — never "the config does
//! not keep", for it does keep; the set is no more.

use crate::domain::param_entries::ParamEntries;
use rules::Coerce;
use serde_json::{Value, json};

/// The mark of the last set a cell was launched from.
pub struct SetProvenance;

impl SetProvenance {
    /// The mark a save of `body` asks to keep, stamped with `now` (epoch seconds, the controller's one clock): the set's id and
    /// name as the page sent them. `None` when the save names no set — or names one unreadably (no id, or an id no set could
    /// have): the mark is optional metadata, and a save is not refused over it; absence is what the board reads as null.
    pub fn asked(body: &Value, now: i64) -> Option<Value> {
        let said = body.get("setProvenance")?.as_object()?;
        let id = Coerce::stripped(said.get("id"));
        if ParamEntries::id(&id).is_err() {
            return None;
        }
        // The name as the set's own text is kept: bounded the same 80 characters a set's name is (`ParamEntries::text`), and an
        // owner's set may have none — the board names such a set by its values, as the cards do.
        let name: String = Coerce::stripped(said.get("name")).chars().take(80).collect();
        Some(json!({"id": id, "name": name, "takenAt": now}))
    }

    /// The mark a slot keeps, as the board reads it: null when it keeps none — absence named, not a guess. A stored mark of no
    /// readable id is none: nothing resolves by it, and the board would say nothing of the set anyway.
    pub fn kept(slot: Option<&Value>) -> Value {
        slot.and_then(|slot| slot.get("setProvenance"))
            .filter(|said| said.is_object() && !Coerce::stripped(said.get("id")).is_empty())
            .cloned()
            .unwrap_or(Value::Null)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::indexing_slicing,
        reason = "a helper of a test may stop where it found something wrong"
    )]

    use super::*;

    #[test]
    fn the_mark_is_the_sets_id_and_name_stamped_with_the_moment() {
        let body = json!({"setProvenance": {"id": "cool", "name": "Cool set"}});
        assert_eq!(
            SetProvenance::asked(&body, 1_700_000_000),
            Some(json!({"id": "cool", "name": "Cool set", "takenAt": 1_700_000_000}))
        );
        assert_eq!(SetProvenance::asked(&json!({"config": {}}), 5), None, "negative: a save that names no set asks for no mark");
        assert_eq!(
            SetProvenance::asked(&json!({"setProvenance": {"name": "no id"}}), 5),
            None,
            "negative: nor does one whose set has no id"
        );
        assert_eq!(
            SetProvenance::asked(&json!({"setProvenance": {"id": "", "name": "x"}}), 5),
            None,
            "negative: an empty id is none"
        );
        assert_eq!(
            SetProvenance::asked(&json!({"setProvenance": {"id": "a/b", "name": "x"}}), 5),
            None,
            "negative: an id no set could have is none"
        );
        assert_eq!(SetProvenance::asked(&json!({"setProvenance": "cool"}), 5), None, "negative: a word is no mark");
        let long = "n".repeat(200);
        let kept = SetProvenance::asked(&json!({"setProvenance": {"id": "cool", "name": long}}), 5).unwrap();
        assert_eq!(kept["name"].as_str().unwrap().chars().count(), 80, "the name is bounded as a set's own name is");
        assert_eq!(
            SetProvenance::asked(&json!({"setProvenance": {"id": "cool", "name": ""}}), 5).unwrap()["name"],
            json!(""),
            "an owner's set may have no name"
        );
    }

    #[test]
    fn a_slot_keeps_the_mark_or_names_its_absence() {
        let mark = json!({"id": "cool", "name": "Cool set", "takenAt": 1_700_000_000});
        assert_eq!(SetProvenance::kept(Some(&json!({"setProvenance": mark}))), mark);
        assert_eq!(
            SetProvenance::kept(Some(&json!({"config": {}}))),
            Value::Null,
            "negative: no mark is null, not an empty object"
        );
        assert_eq!(SetProvenance::kept(None), Value::Null, "negative: nor is a slot that is not there");
        assert_eq!(
            SetProvenance::kept(Some(&json!({"setProvenance": {"name": "no id"}}))),
            Value::Null,
            "negative: a mark of no id resolves nothing"
        );
    }
}
