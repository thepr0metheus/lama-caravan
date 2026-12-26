//! What is said of the runs of the assemblies (issue #737), a line at a time: the journal is a list of such lines (`store/run_journal.rs`), and all
//! that is known of the runs is what they say together (`domain/run_record.rs`). A run is a process, from its start to its end.
//!
//! Five kinds of line, each with the moment it was said (`at`): what is known of a run; a time a machine was not heard; the moment the record
//! begins; when each machine was last heard, which is what the runs that ended while the controller did not run ended by; and the last word of a
//! controller that ends: whatever it heard stands above. A run has a number, and every line of it carries that number and says it whole: one as it
//! begins, one as more is learnt of it, one as it is over. The last of them holds, so nothing is guessed as the lines are read, and a run needs
//! none but its last.

use crate::config::shown::ShownLine;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// One run of an assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Its number.
    pub id: i64,
    /// Its cell.
    pub cell: String,
    /// What the assembly was called as it began: it may be deleted since, or run another model.
    pub name: String,
    /// Whether the controller kept a record of the assembly, and called it so. Until it does, the run is called by its model's file.
    pub kept: bool,
    /// The cards it ran on: an empty list on the processor, none where neither its machine nor its settings said them.
    pub cards: Option<Vec<u32>>,
    /// Whether its machine found it on them, all of them. Until it did, they are the ones its settings name.
    pub found: bool,
    /// The number of its process on the machine; none from a scout that says none.
    pub pid: Option<i64>,
    /// When its process began; none where nobody heard it.
    pub from: Option<i64>,
    /// How it ended; none while it goes on.
    pub end: Option<End>,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    /// When.
    pub at: i64,
    /// Whether its machine was heard then. Where it was not, `at` is its last report before: the run was there, and nobody knows for how long after.
    pub heard: bool,
    /// How many deaths of its cell the scout had counted as the run was gone, where this one was not among them yet; none where it was, or where
    /// the run did not die. The scout counts a death a moment after it says that the process is gone (`Falls`).
    pub uncounted: Option<i64>,
}

impl Run {
    /// As the board's answer says it.
    pub fn said(&self) -> Value {
        json!({"cellId": self.cell, "name": self.name, "kept": self.kept, "cards": self.cards, "from": self.from, "to": self.end.map(|end| end.at)})
    }

    /// As its line says it.
    fn json(&self) -> Value {
        json!({
            "id": self.id, "cellId": self.cell, "name": self.name, "kept": self.kept, "cards": self.cards, "found": self.found, "pid": self.pid,
            "from": self.from, "to": self.end.map(|end| end.at), "heard": self.end.map(|end| end.heard),
            "uncounted": self.end.and_then(|end| end.uncounted),
        })
    }

    /// What its line says; none where it does not say all of it.
    fn read(line: &Value) -> Option<Self> {
        let word = |key: &str| line.get(key).and_then(Value::as_str).map(str::to_string);
        let flag = |key: &str| line.get(key).and_then(Value::as_bool);
        let number = |key: &str| match line.get(key)? {
            Value::Null => Some(None),
            said => said.as_i64().map(Some),
        };
        let cards = match line.get("cards")? {
            Value::Null => None,
            said => Some(said.as_array()?.iter().map(|card| u32::try_from(card.as_u64()?).ok()).collect::<Option<Vec<u32>>>()?),
        };
        let end = match number("to")? {
            Some(at) => Some(End { at, heard: flag("heard")?, uncounted: number("uncounted")? }),
            None => None,
        };
        let (id, cell, name) = (line.get("id")?.as_i64()?, word("cellId")?, word("name")?);
        let (kept, found) = (flag("kept")?, flag("found")?);
        // The word of a machine is read as a report's is: of a line the secrets in it are hidden.
        let name = if kept { name } else { ShownLine::model(name) };
        Some(Self { id, cell, name, kept, cards, found, pid: number("pid")?, from: number("from")?, end })
    }

    /// Whether the two could not go on side by side: one cell, or a card of both.
    pub fn meets(&self, other: &Self) -> bool {
        let cards = |run: &Self| run.cards.clone().unwrap_or_default(); // absent-ok: a run of no known card meets nobody on one
        self.cell == other.cell || cards(self).iter().any(|card| cards(other).contains(card))
    }
}

/// Whose silence left a time with no word of a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silent {
    /// The machine did not report while the controller listened.
    Machine,
    /// The controller did not run, or did not write down what it heard: what the machine did then nobody can say.
    Caravan,
}

impl Silent {
    fn word(self) -> &'static str {
        match self {
            Self::Machine => "machine",
            Self::Caravan => "caravan",
        }
    }

    fn read(word: &str) -> Option<Self> {
        [Self::Machine, Self::Caravan].into_iter().find(|silent| silent.word() == word)
    }
}

/// A time nothing is known of a machine: from its last report before it to its first one after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    /// The last report before it.
    pub from: i64,
    /// The first one after it.
    pub to: i64,
    /// Whose it was.
    pub silent: Silent,
}

impl Gap {
    /// As its line and the board's answer say it.
    pub fn json(&self) -> Value {
        json!({"from": self.from, "to": self.to, "silent": self.silent.word()})
    }

    fn read(line: &Value) -> Option<Self> {
        let moment = |key: &str| line.get(key).and_then(Value::as_i64);
        Some(Self { from: moment("from")?, to: moment("to")?, silent: Silent::read(line.get("silent")?.as_str()?)? })
    }
}

/// What one line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// All that is known of a run of this machine.
    Run(String, Run),
    /// This machine was not heard.
    Silence(String, Gap),
    /// The record begins here: what was before it, or between it and the line before, is not all written down.
    Since,
    /// When each machine was last heard, by its id.
    Heard(BTreeMap<String, i64>),
    /// The controller ended, and every report it took is in the lines above. It vouches for itself alone: these machines said nothing to it, and may
    /// have said something before it that is not here (`RunRecord::misses`).
    Left(BTreeSet<String>),
}

/// One line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunLine {
    /// When it was said, by the controller's clock.
    pub at: i64,
    /// What it says.
    pub said: Said,
}

impl RunLine {
    const RUN: &'static str = "run";
    const SILENCE: &'static str = "silence";
    const SINCE: &'static str = "since";
    const HEARD: &'static str = "heard";
    const LEFT: &'static str = "left";

    /// The run it is of, and its machine; none for a line of another kind.
    pub fn run(&self) -> Option<(&str, &Run)> {
        if let Said::Run(host, run) = &self.said { Some((host, run)) } else { None }
    }

    /// The line as the file keeps it.
    pub fn json(&self) -> Value {
        let (kind, host, said) = match &self.said {
            Said::Run(host, run) => (Self::RUN, Some(host), run.json()),
            Said::Silence(host, gap) => (Self::SILENCE, Some(host), gap.json()),
            Said::Since => (Self::SINCE, None, json!({})),
            Said::Heard(hosts) => (Self::HEARD, None, json!({"hosts": hosts})),
            Said::Left(missed) => (Self::LEFT, None, json!({"missed": missed})),
        };
        let mut line = Map::from_iter([("at".to_string(), json!(self.at)), ("kind".to_string(), json!(kind))]);
        line.extend(host.map(|host| ("hostId".to_string(), json!(host))));
        line.extend(said.as_object().cloned().unwrap_or_default()); // absent-ok: each of the five is an object, made above
        Value::Object(line)
    }

    /// What a line of the file says; none for one that says nothing whole, or a kind this release does not know.
    pub fn read(line: &Value) -> Option<Self> {
        let host = || line.get("hostId").and_then(Value::as_str).map(str::to_string);
        let said = match line.get("kind")?.as_str()? {
            Self::RUN => Said::Run(host()?, Run::read(line)?),
            Self::SILENCE => Said::Silence(host()?, Gap::read(line)?),
            Self::SINCE => Said::Since,
            Self::HEARD => {
                let hosts = line.get("hosts")?.as_object()?.iter();
                Said::Heard(hosts.map(|(host, at)| Some((host.clone(), at.as_i64()?))).collect::<Option<_>>()?)
            }
            Self::LEFT => {
                let missed = line.get("missed")?.as_array()?.iter();
                Said::Left(missed.map(|host| Some(host.as_str()?.to_string())).collect::<Option<_>>()?)
            }
            _ => return None,
        };
        Some(Self { at: line.get("at")?.as_i64()?, said })
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;

    fn over(cell: &str, cards: Option<Vec<u32>>) -> Run {
        let end = End { at: 1_200, heard: true, uncounted: None };
        let name = "Sierra-9B".to_string();
        Run {
            id: 7,
            cell: cell.to_string(),
            name,
            kept: true,
            cards,
            found: true,
            pid: Some(41),
            from: Some(1_000),
            end: Some(end),
        }
    }

    #[test]
    fn every_kind_of_line_is_read_back_as_it_was_said() {
        let gap = Gap { from: 1_000, to: 1_500, silent: Silent::Machine };
        let unheard = End { at: 1_200, heard: false, uncounted: Some(2) };
        for said in [
            Said::Run("box".to_string(), over("c1", Some(vec![0, 1]))),
            Said::Run("box".to_string(), Run { end: None, ..over("c1", Some(vec![])) }),
            Said::Run("box".to_string(), Run { from: None, pid: None, end: Some(unheard), ..over("c1", None) }),
            Said::Run("box".to_string(), Run { kept: false, found: false, ..over("c1", None) }),
            Said::Silence("box".to_string(), gap),
            Said::Silence("box".to_string(), Gap { silent: Silent::Caravan, ..gap }),
            Said::Since,
            Said::Heard(BTreeMap::from([("box".to_string(), 1_490), ("far".to_string(), 1_100)])),
            Said::Left(BTreeSet::new()),
            Said::Left(BTreeSet::from(["far".to_string()])),
        ] {
            let line = RunLine { at: 1_500, said };
            assert_eq!(RunLine::read(&line.json()), Some(line.clone()), "{:?}", line.json());
        }
    }

    #[test]
    fn a_run_no_record_names_is_read_with_its_keys_hidden() {
        let line = |kept: bool, name: &str| {
            let run = Run { kept, name: name.to_string(), ..over("c1", None) };
            RunLine { at: 1_500, said: Said::Run("box".to_string(), run) }
        };
        for (kept, name, read) in [
            (false, "serve --api-key fake", "serve --api-key ••••"),
            (false, "Sierra 9B.gguf", "Sierra 9B.gguf"),
            (true, "Sierra --token 9B", "Sierra --token 9B"),
        ] {
            assert_eq!(RunLine::read(&line(kept, name).json()), Some(line(kept, read)), "{name}, kept: {kept}");
        }
    }

    #[test]
    fn a_line_that_does_not_say_all_of_its_kind_is_not_read() {
        let whole = RunLine { at: 1_500, said: Said::Run("box".to_string(), over("c1", Some(vec![0]))) }.json();
        for key in whole.as_object().unwrap().keys() {
            let mut torn = whole.clone();
            torn.as_object_mut().unwrap().remove(key);
            assert_eq!(RunLine::read(&torn), None, "with no {key}");
        }
        let mut later = whole.clone();
        later["kind"] = json!("moved");
        assert_eq!(RunLine::read(&later), None, "negative: a kind of a later release is not guessed at");
        let mut nobody = whole;
        nobody["from"] = json!("noon");
        assert_eq!(RunLine::read(&nobody), None, "negative: a start that is no moment is not «nobody heard it»");
    }

    #[test]
    fn two_runs_meet_in_a_cell_or_on_a_card() {
        assert!(over("c1", Some(vec![0, 1])).meets(&over("c2", Some(vec![1]))), "a card of both");
        assert!(over("c1", Some(vec![0])).meets(&over("c1", Some(vec![1]))), "one cell on another card");
        assert!(!over("c1", Some(vec![0])).meets(&over("c2", Some(vec![1]))), "negative: neither");
        assert!(!over("c1", None).meets(&over("c2", None)), "negative: cards nobody knows are no card of both");
    }
}
