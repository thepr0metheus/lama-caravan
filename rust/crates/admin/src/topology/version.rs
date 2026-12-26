//! The version of the board's picture (issue #85, stage 3): the same while what the picture says is the same, a new one with any change
//! of it. A page that read version `v` asks again with `If-None-Match: W/"v"`, and while nothing changed it is answered 304 with no body
//! — the live board was read every 1.9 s, 68 KB zipped each time, though a scout's report changed it once in two or three reads.
//!
//! The version is counted from what the picture says, not kept up to date by each place that changes the state: a change that no one
//! remembered to count would leave a page drawing an old picture as the current one. Only the moment of the answer (`time`) and the
//! version itself are left out: nothing else in the picture runs with the clock since stage 3 — the ages are times now (`lastSeen`,
//! `startedAt`), and the page counts them itself. The epoch is this run's own: a version heard from the controller before a restart is
//! no version of this one.

use super::changes::PictureItems;
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, PoisonError};

/// The board's version: this run's epoch, and a count of the different pictures this run has answered.
pub struct BoardVersion {
    epoch: String,
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    count: u64,
    said: Option<u64>,
    /// The item sums of the last pictures, by their count: what a page that holds one of them is told changed since (stage 4).
    kept: VecDeque<(u64, BTreeMap<String, u64>)>,
}

impl BoardVersion {
    /// The versions of a run that started at `started` (the controller's clock, seconds): its epoch is that moment to the microsecond
    /// and the process — two runs never share one.
    pub fn starting(started: f64) -> Self {
        let micros = (started.max(0.0) * 1_000_000.0) as u128;
        Self { epoch: format!("{micros:x}{:x}", std::process::id()), held: Mutex::new(Held::default()) }
    }

    /// How many pictures back a page may hold and still be told only what changed: a page that held an older one reads the whole.
    const KEPT: usize = 16;

    /// The version of `answer`: the one before when it says what the one before said, else the next one. The moment of the answer and
    /// the version itself are not counted (`PictureItems` leaves them out).
    pub fn of(&self, answer: &Value) -> String {
        let sums = PictureItems::sums(answer);
        let said = PictureItems::whole(&sums);
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held.said != Some(said) {
            held.count += 1;
            held.said = Some(said);
            let count = held.count;
            held.kept.push_back((count, sums));
            while held.kept.len() > Self::KEPT {
                held.kept.pop_front();
            }
        }
        format!("{}-{}", self.epoch, held.count)
    }

    /// What changed in `picture` (stamped by `of`) since version `since`; `None` when `since` is no picture this run keeps — another
    /// run's, one too old, or none at all — and the asker reads the whole picture.
    pub fn changes(&self, picture: &Value, since: &str) -> Option<Value> {
        let (epoch, count) = since.rsplit_once('-')?;
        let count: u64 = count.parse().ok()?;
        if epoch != self.epoch {
            return None;
        }
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let before = held.kept.iter().find(|(kept, _)| *kept == count).map(|(_, sums)| sums.clone())?;
        drop(held);
        Some(PictureItems::changes(picture, &before, since))
    }

    /// What ends the version of a picture some of which is hidden from its reader (#772): such a picture is another one, and a page that held it before
    /// its account became an administrator's — or the other way round — reads the whole anew.
    const LESS: char = 'v';

    /// Version `version` as it is told to one who reads the whole picture, or `less` of it.
    pub fn told(version: &str, less: bool) -> String {
        if less { format!("{version}{}", Self::LESS) } else { version.to_string() }
    }

    /// The version a reader holds, from the word it was told; none for a word told to a reader of the other kind.
    pub fn held(told: &str, less: bool) -> Option<&str> {
        let whole = told.strip_suffix(Self::LESS);
        if less { whole } else { whole.is_none().then_some(told) }
    }

    /// The version as an entity tag: weak, for the body is zipped or not as the client asks.
    pub fn tag(version: &str) -> String {
        format!("W/\"{version}\"")
    }

    /// Whether a request's `If-None-Match` names this tag (a list of them, or `*`, as RFC 9110 says): the weak comparison.
    pub fn asked(if_none_match: Option<&str>, tag: &str) -> bool {
        let bare = |said: &str| said.trim().trim_start_matches("W/").to_string();
        if_none_match.is_some_and(|said| said.split(',').any(|one| one.trim() == "*" || bare(one) == bare(tag)))
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_same_picture_keeps_its_version_and_any_change_makes_the_next() {
        let versions = BoardVersion::starting(1000.0);
        let first = versions.of(&json!({"nodes": [{"id": "box", "lastSeen": 1000}], "time": 1000}));
        let again = versions.of(&json!({"nodes": [{"id": "box", "lastSeen": 1000}], "time": 1007, "stateVersion": first}));
        assert_eq!(again, first, "the moment of the answer and the version itself are not counted: the picture is the same");
        let moved = versions.of(&json!({"nodes": [{"id": "box", "lastSeen": 1005}], "time": 1007}));
        assert_ne!(moved, first, "negative: a report heard — anything the picture says — makes the next version");
        assert!(moved.ends_with("-2") && first.ends_with("-1"), "counted one by one");
    }

    #[test]
    fn a_restart_s_versions_are_its_own() {
        let before = BoardVersion { epoch: "aaa".to_string(), held: Mutex::new(Held::default()) };
        let after = BoardVersion { epoch: "bbb".to_string(), held: Mutex::new(Held::default()) };
        let picture = json!({"nodes": []});
        assert_ne!(before.of(&picture), after.of(&picture), "the first version of a new run is not the first of the old one");
    }

    #[test]
    fn changes_are_told_since_a_picture_this_run_keeps_and_no_older() {
        let versions = BoardVersion::starting(1000.0);
        let picture = |n: i64| json!({"nodes": [{"id": "box", "used": n}], "time": 1000});
        let first = versions.of(&picture(0));
        let second = versions.of(&picture(1));
        let changes = versions.changes(&picture(1), &first).unwrap();
        assert_eq!(
            (changes["changesSince"].clone(), changes["nodes"].clone()),
            (json!(first), json!([{"id": "box", "used": 1}])),
            "since a version this run said: what changed"
        );
        let (epoch, _) = first.rsplit_once('-').unwrap();
        for said in [format!("{epoch}-99"), "other-1".to_string(), "nothing".to_string(), format!("{epoch}-x"), String::new()] {
            assert!(versions.changes(&picture(1), &said).is_none(), "negative: {said:?} is no picture this run keeps");
        }
        for n in 2..=BoardVersion::KEPT as i64 {
            versions.of(&picture(n));
        }
        assert!(versions.changes(&picture(0), &second).is_some(), "the last pictures are kept, {} of them", BoardVersion::KEPT);
        assert!(versions.changes(&picture(0), &first).is_none(), "negative: a picture older than those — the whole one is read");
    }

    #[test]
    fn a_picture_with_less_in_it_has_a_version_of_its_own() {
        for less in [false, true] {
            let told = BoardVersion::told("e1-7", less);
            assert_eq!(BoardVersion::held(&told, less), Some("e1-7"), "{told}");
            assert_eq!(
                BoardVersion::held(&told, !less),
                None,
                "negative: the other reader's word names no picture of this one's: {told}"
            );
        }
        assert!(!BoardVersion::asked(Some(&BoardVersion::tag("e1-7")), &BoardVersion::tag(&BoardVersion::told("e1-7", true))));
    }

    #[test]
    fn if_none_match_is_read_as_the_rfc_says() {
        let tag = BoardVersion::tag("e1-7");
        assert_eq!(tag, "W/\"e1-7\"");
        for said in ["W/\"e1-7\"", "\"e1-7\"", "W/\"e0-1\", W/\"e1-7\"", "*"] {
            assert!(BoardVersion::asked(Some(said), &tag), "{said}");
        }
        for said in ["W/\"e1-6\"", "", "e1-7x"] {
            assert!(!BoardVersion::asked(Some(said), &tag), "negative: {said}");
        }
        assert!(!BoardVersion::asked(None, &tag), "negative: no field, no 304");
    }
}
