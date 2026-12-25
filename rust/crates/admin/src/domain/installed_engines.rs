//! The engines a machine installed from their packages (#222), as the controller keeps a scout's word on them: `installedEngines` of its
//! report, each version with its folder, its size, its commit and how its install ended. `null` for the whole list is a scout that does
//! not say (before 2.56.0): what it has installed is not known, which is not "nothing installed".

use super::engine::EngineReport;
use rules::{Coerce, EngineFolder, EnginePlan, PinForms};
use serde_json::{Map, Value, json};

/// The list as the record keeps it: each field typed and bounded, as a word of a program on somebody's machine that lands on this
/// controller's disk and on every drawing of the machine.
pub struct InstalledEngines;

/// What a machine's list says of one version of an engine (#714). Each case is its own word: an install that failed, a list nobody
/// sent and a version that is not there are never drawn as one another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Installed whole: the word `installed`, in a folder by its full path.
    Installed(String),
    /// Another word of the list: `installing`, `failed`, `interrupted`, `unreadable`.
    Said(&'static str),
    /// The list is known and names no such version.
    Absent,
    /// No list (`null`: a scout before 2.56.0, or none reported yet), or one at its bound that names no such version.
    Unknown,
}

impl Standing {
    const UNREADABLE: &'static str = "unreadable";

    /// Its word, as `onMachines` says it.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Installed(_) => "installed",
            Self::Said(word) => word,
            Self::Absent => "absent",
            Self::Unknown => "unknown",
        }
    }
}

impl InstalledEngines {
    const MOST: usize = 64;
    /// How an install stands: the scout's words (`MarkState`, and its two readings of a mark it cannot take as one).
    pub const STATES: [&'static str; 5] = ["installing", "installed", "failed", "interrupted", "unreadable"];

    /// The list a report says; `null` when it says none.
    pub fn clean(raw: Option<&Value>) -> Value {
        let Some(list) = raw.and_then(Value::as_array) else {
            return Value::Null;
        };
        Value::Array(list.iter().take(Self::MOST).filter_map(Self::version).collect())
    }

    /// One version, or none for a row that names no engine, no version or no state of an install.
    fn version(raw: &Value) -> Option<Value> {
        let word = |key: &str| raw.get(key).and_then(Value::as_str).filter(|word| EngineFolder::holds(word));
        let (engine, version) = (word("engine")?, word("version")?);
        let state = raw.get("state").and_then(Value::as_str).filter(|state| Self::STATES.contains(state))?;
        let text = |key: &str, most: usize| Coerce::first_letters(&Coerce::text(raw.get(key)), most).to_string();
        let mut row = Map::new();
        row.insert("engine".to_string(), json!(engine));
        row.insert("version".to_string(), json!(version));
        row.insert("state".to_string(), json!(state));
        row.insert("path".to_string(), json!(text("path", 300)));
        // A size nobody measured stays none: never a zero.
        row.insert("sizeBytes".to_string(), EngineReport::size(raw.get("sizeBytes")));
        let commit = raw.get("commit").and_then(Value::as_str).filter(|commit| PinForms::commit(commit));
        row.insert("commit".to_string(), commit.map_or(Value::Null, |commit| json!(commit)));
        if raw.get("peerAmpere").and_then(Value::as_bool) == Some(true) {
            row.insert("peerAmpere".to_string(), json!(true));
        }
        row.insert("source".to_string(), Self::source(engine, raw.get("source")));
        for key in ["startedAt", "finishedAt"] {
            row.insert(key.to_string(), raw.get(key).and_then(Value::as_i64).map_or(Value::Null, |at| json!(at)));
        }
        row.insert("error".to_string(), json!(text("error", 500)));
        Some(Value::Object(row))
    }

    /// The folder on the machine of `engine`'s `version`, when the machine's list says it is installed there whole: what a start of the
    /// engine runs on (`rules::EngineHome::ENV`) when it is the version in use (`EngineUse`). None when the list names no such version,
    /// names it otherwise (failed, interrupted, installing), or is not known (`null`, a scout before 2.56.0).
    pub fn folder(installed: Option<&Value>, engine: &str, version: &str) -> Option<String> {
        match Self::standing(installed, engine, version) {
            Standing::Installed(path) => Some(path),
            Standing::Said(_) | Standing::Absent | Standing::Unknown => None,
        }
    }

    /// What the machine's list says of `engine`'s `version` (#714): the one reading of it, which `folder` and an engine ID's
    /// `onMachines` both take. The words are the folder's own: a folder named otherwise, by case too, is another version.
    pub fn standing(installed: Option<&Value>, engine: &str, version: &str) -> Standing {
        let Some(rows) = installed.and_then(Value::as_array) else {
            return Standing::Unknown;
        };
        let said = |row: &Value, key: &str| row.get(key).and_then(Value::as_str).map(str::to_string);
        let found = rows
            .iter()
            .find(|row| said(row, "engine").as_deref() == Some(engine) && said(row, "version").as_deref() == Some(version));
        let Some(row) = found else {
            // A list at its bound may have left the version out: one more row could be it.
            return if rows.len() >= Self::MOST { Standing::Unknown } else { Standing::Absent };
        };
        let state = said(row, "state");
        match Self::STATES.iter().find(|word| Some(**word) == state.as_deref()).copied() {
            Some("installed") => match said(row, "path").filter(|path| path.starts_with('/')) {
                Some(path) => Standing::Installed(path),
                // Installed by its word, in no folder a start can find: nothing runs there, and it is not absent either.
                None => Standing::Said(Standing::UNREADABLE),
            },
            Some(word) => Standing::Said(word),
            None => Standing::Said(Standing::UNREADABLE),
        }
    }

    /// The versions of `engine` the machine's list says are installed there whole, in its order: none when it names none so, and none for
    /// a list that is not known (`null`) — not known is said by the list itself, not by this.
    pub fn whole(installed: Option<&Value>, engine: &str) -> Vec<String> {
        let rows = installed.and_then(Value::as_array).into_iter().flatten();
        let versions = rows.filter_map(|row| {
            (row.get("engine").and_then(Value::as_str) == Some(engine))
                .then(|| row.get("version").and_then(Value::as_str))
                .flatten()
        });
        versions.filter(|version| Self::folder(installed, engine, version).is_some()).map(str::to_string).collect()
    }

    /// Where the version came from, read as a scout reads a plan's source and written back as a plan writes it; none when it does not
    /// read so.
    fn source(engine: &str, said: Option<&Value>) -> Value {
        let Some(said) = said else { return Value::Null };
        EnginePlan::read(&json!({"engine": engine, "source": said})).map_or(Value::Null, |plan| plan.source.json())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scout_that_says_nothing_is_not_known_and_one_that_looked_says_what_it_found() {
        assert_eq!(InstalledEngines::clean(None), Value::Null, "a scout of before: not known, not nothing");
        assert_eq!(InstalledEngines::clean(Some(&json!("nope"))), Value::Null);
        assert_eq!(InstalledEngines::clean(Some(&json!([]))), json!([]), "looked, and nothing is installed");
    }

    #[test]
    fn a_version_is_kept_typed_and_bounded_and_a_row_that_names_none_goes() {
        let commit = "0123456789abcdef0123456789abcdef01234567";
        let said = json!([
            {"engine": "sample", "version": "v1", "state": "installed", "path": "/home/u/engines/sample/v1", "sizeBytes": 2048,
             "commit": commit, "source": {"git": {"url": "https://x/s.git", "tag": "v1", "commit": commit}}, "startedAt": 10,
             "finishedAt": 20, "stray": "dropped"},
            {"engine": "sample", "version": "v2", "state": "failed", "error": "e".repeat(600), "sizeBytes": -1, "commit": "v2",
             "source": {"git": {"url": "https://x/s.git", "tag": "v2", "commit": "nope"}}},
            {"engine": "../etc", "version": "v1", "state": "installed"},
            {"engine": "sample", "version": "v3", "state": "sideways"},
            "not a row",
        ]);
        let kept = InstalledEngines::clean(Some(&said));
        assert_eq!(
            kept[0],
            json!({"engine": "sample", "version": "v1", "state": "installed", "path": "/home/u/engines/sample/v1", "sizeBytes": 2048,
                   "commit": commit, "source": {"git": {"url": "https://x/s.git", "tag": "v1", "commit": commit}}, "startedAt": 10,
                   "finishedAt": 20, "error": ""})
        );
        let failed = &kept[1];
        assert_eq!(
            (failed["sizeBytes"].clone(), failed["commit"].clone(), failed["source"].clone()),
            (Value::Null, Value::Null, Value::Null)
        );
        assert_eq!(failed["error"].as_str().map(str::len), Some(500), "a refusal's words are cut, not dropped");
        assert_eq!(kept.as_array().map(Vec::len), Some(2), "a row that names no engine or no state of an install goes");
    }

    /// Issue #229: a start runs on the folder of the version in use, where the machine says that version stands whole.
    #[test]
    fn a_start_finds_the_folder_of_a_version_where_the_machine_installed_it_whole() {
        let row = |version: &str, state: &str, path: &str| json!({"engine": "sample", "version": version, "state": state, "path": path});
        let installed =
            json!([row("0.9", "installed", "/home/u/engines/sample/0.9"), row("1.0", "installed", "/home/u/engines/sample/1.0")]);
        assert_eq!(InstalledEngines::folder(Some(&installed), "sample", "1.0").as_deref(), Some("/home/u/engines/sample/1.0"));
        assert_eq!(InstalledEngines::folder(Some(&installed), "sample", "0.9").as_deref(), Some("/home/u/engines/sample/0.9"));
        for (said, why) in [
            (json!([row("0.9", "installed", "/home/u/engines/sample/0.9")]), "another version is another engine"),
            (json!([row("1.0", "failed", "/home/u/engines/sample/1.0")]), "a failed install runs nothing"),
            (json!([row("1.0", "interrupted", "/home/u/engines/sample/1.0")]), "nor one the scout stopped under"),
            (json!([{"engine": "other", "version": "1.0", "state": "installed", "path": "/x"}]), "another engine's folder"),
            (json!([row("1.0", "installed", "")]), "a row that names no folder"),
            (json!([]), "nothing installed"),
            (Value::Null, "not known: a scout before 2.56.0"),
        ] {
            assert_eq!(InstalledEngines::folder(Some(&said), "sample", "1.0"), None, "negative: {why}");
        }
        assert_eq!(InstalledEngines::folder(None, "sample", "1.0"), None, "negative: a machine that never reported");
        let mixed = json!([
            row("0.9", "installed", "/home/u/engines/sample/0.9"), row("1.0", "failed", "/home/u/engines/sample/1.0"),
            row("1.1", "installed", "/home/u/engines/sample/1.1"), {"engine": "other", "version": "2", "state": "installed", "path": "/o"},
        ]);
        assert_eq!(InstalledEngines::whole(Some(&mixed), "sample"), ["0.9", "1.1"], "the versions it holds whole, in its order");
        assert!(InstalledEngines::whole(Some(&json!([])), "sample").is_empty(), "negative: nothing installed");
        assert!(InstalledEngines::whole(None, "sample").is_empty(), "negative: a list not known names none");
    }
}
