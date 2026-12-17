//! The cells the controller keeps for this machine, as its answer to a heartbeat says them, by their own names. A cell this scout has not started since its own start is then a model of its machine too,
//! stopped: on 2026-10-25 the entry named 8 of the 17 ports the controller's pools led to. `None` until a controller has said them: not knowing the cells is not "no cells". What the network says is checked:
//! a cell named in no cell's words, a field that is no text is left out. A cell is said with no port: it holds one only while it runs (Papyrus `caravan-scout-port-lease`).
//!
//! Each cell comes with the controller's word on its start (issue #355): `startRefused`, the words its on-demand groups refuse a start
//! of it in now, null where they let it through. The list is kept in `state.json`, so the word outlives this scout and its machine's
//! boot: it is what a start goes by while the controller does not answer (`SavedStarts`). It keeps the first `MAX` cells of the
//! controller's list, and says where it cut a longer one (the review's I2 on !1149): a cell past the cut is no cell the controller let
//! through — its last word, a refusal or none, is not known here. A decision on a cell reads the list and the mark of its cut in one
//! reading of the state (`last_list`, the review's I5 on 03f2ef762): never the one of an answer and the other of the next.

use crate::state::ScoutState;
use rules::{CellId, Coerce, ModelName};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// One cell as the controller said it.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownCell {
    /// The settings its model's name is made of.
    pub config: Value,
    /// Where its model lies.
    pub model_path: String,
    /// The controller's words refusing a start of it, as of its last answer; none where it let a start through, or said nothing of it.
    pub start_refused: Option<String>,
}

impl KnownCell {
    /// What its settings call it now; `id` names it when nothing else does.
    pub fn name(&self, id: &str) -> String {
        ModelName::of(Some(&self.config), &self.model_path, id)
    }
}

/// The list.
pub struct KnownCells {
    state: Arc<ScoutState>,
}

impl KnownCells {
    const KEY: &'static str = "knownCells";
    /// The key of the mark of a list cut at `MAX`: present, and true, only while the controller's last list was longer.
    const CUT: &'static str = "knownCellsCut";
    /// The most cells the list keeps: `state.json` stays bounded whatever the controller says (each cell's words are bounded too).
    pub const MAX: usize = 500;
    const FIELDS: [&'static str; 6] = ["MODEL_NAME", "ALIAS", "RUNNER", "WHISPER_MODEL", "MOONSHINE_MODEL", "MODEL_FILE"];
    const FIELD_LETTERS: usize = 400;
    const PATH_LETTERS: usize = 1000;
    const REFUSAL_LETTERS: usize = 600;

    /// The list of this state.
    pub fn new(state: Arc<ScoutState>) -> Self {
        Self { state }
    }

    /// What a controller said, or `None` when it said no list. A cell is named by its `id`; a list of before named ports, and is
    /// read as no list: its cells come again with the controller's next answer, by their names.
    pub fn clean(raw: Option<&Value>) -> Option<BTreeMap<String, KnownCell>> {
        let list = raw?.as_array()?;
        if list.iter().any(|item| item.get("id").is_none() && item.get("port").is_some()) {
            return None;
        }
        let mut out = BTreeMap::new();
        for item in list.iter().take(Self::MAX) {
            let Some(id) = item.get("id").filter(|id| id.is_string()).and_then(CellId::read) else {
                continue;
            };
            let mut named = Map::new();
            for (key, value) in item.get("config").and_then(Value::as_object).into_iter().flatten() {
                let readable = value.is_string() || value.as_i64().is_some();
                if readable && Self::FIELDS.contains(&key.as_str()) {
                    named.insert(key.clone(), json!(Coerce::first_letters(&Coerce::text(Some(value)), Self::FIELD_LETTERS)));
                }
            }
            let path = item
                .get("modelPath")
                .and_then(Value::as_str)
                .map_or("", |path| Coerce::first_letters(path, Self::PATH_LETTERS))
                .to_string();
            let start_refused = item
                .get("startRefused")
                .and_then(Value::as_str)
                .map(|words| Coerce::first_letters(Coerce::strip(words), Self::REFUSAL_LETTERS).to_string())
                .filter(|words| !words.is_empty());
            out.insert(id, KnownCell { config: Value::Object(named), model_path: path, start_refused });
        }
        Some(out)
    }

    /// Keeps the cells a controller's answer to a heartbeat says, and whether it said more than `MAX`: those past them are not kept,
    /// and the list says so (`past_the_cut`). An answer that says none changes nothing.
    pub fn take(&self, answer: &Value) {
        let Some(cells) = Self::clean(answer.get("cells")) else {
            return;
        };
        let cut = answer.get("cells").and_then(Value::as_array).is_some_and(|list| list.len() > Self::MAX);
        let rows: Vec<Value> = cells
            .iter()
            .map(|(id, cell)| {
                json!({"id": id, "config": cell.config, "modelPath": cell.model_path, "startRefused": cell.start_refused})
            })
            .collect();
        self.state.change(|doc| {
            doc.insert(Self::KEY.to_string(), Value::Array(rows));
            if cut {
                doc.insert(Self::CUT.to_string(), Value::Bool(true));
            } else {
                doc.remove(Self::CUT);
            }
        });
    }

    /// Unpairing forgets them with the controller, and the mark of a cut with them.
    pub fn forget(&self) {
        if self.state.get(Self::KEY).is_some() || self.state.get(Self::CUT).is_some() {
            self.state.change(|doc| {
                doc.remove(Self::KEY);
                doc.remove(Self::CUT);
            });
        }
    }

    /// The controller's last list as one reading of the state: its cells and whether it was cut, read together under one hold of the
    /// state (the review's I5 on 03f2ef762). Read apart, a decision took the cells of one answer and the mark of the next: a cell past the
    /// cut of the first, kept by the second with its refusal, was neither refused nor past the cut, and started.
    pub fn last_list(&self) -> LastList {
        self.state
            .read(|doc| LastList { cells: Self::clean(doc.get(Self::KEY)), cut: doc.get(Self::CUT) == Some(&Value::Bool(true)) })
    }

    /// The cells by name, when a controller has said them.
    pub fn cells(&self) -> Option<BTreeMap<String, KnownCell>> {
        Self::clean(self.state.get(Self::KEY).as_ref())
    }

    /// What the controller's settings call the cell's model now, "" when it does not keep the cell.
    pub fn name(&self, id: &str) -> String {
        // absent-ok: "" says the controller does not keep the cell.
        self.cells().and_then(|cells| cells.get(id).map(|cell| cell.name(id))).unwrap_or_default()
    }
}

/// The controller's last list of this machine's cells, as one reading of the state keeps it (`KnownCells::last_list`): its cells, none
/// until a controller has said them, and whether it was cut at `KnownCells::MAX`.
#[derive(Debug, Clone, PartialEq)]
pub struct LastList {
    cells: Option<BTreeMap<String, KnownCell>>,
    cut: bool,
}

/// The last word of the controller's last list on the start of one cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastWord {
    /// It refused the start, in these words (issue #355).
    Refused(String),
    /// The cell is past the cut of a list longer than the scout keeps: its last word, a refusal or none, is not kept here (the review's I2
    /// on !1149).
    PastTheCut,
    /// It let the start through, or said nothing of the cell: a list that was not cut says no cell it does not keep.
    Unsaid,
}

impl LastList {
    /// The last word of this list on the start of cell `id`.
    pub fn word(&self, id: &str) -> LastWord {
        match self.cells.as_ref().map(|cells| cells.get(id)) {
            Some(Some(cell)) => cell.start_refused.clone().map_or(LastWord::Unsaid, LastWord::Refused),
            Some(None) if self.cut => LastWord::PastTheCut,
            Some(None) | None => LastWord::Unsaid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_network_says_is_checked() {
        let said = json!([
            {"id": "c22001", "config": {"MODEL_NAME": "m", "SECRET": "x", "ALIAS": true, "RUNNER": 3}, "modelPath": "a/b.gguf"},
            {"id": 22002},
            {"id": "x"},
            {"id": true},
            "text",
            {"id": "c3f9a02b1", "config": [1], "modelPath": 5, "startRefused": "  on GPU 1, the group's  "},
            {"id": "c3f9a02b2", "startRefused": 7},
            {"id": "c3f9a02b3", "startRefused": " "},
        ]);
        let cells = KnownCells::clean(Some(&said)).unwrap();
        assert_eq!(cells.keys().cloned().collect::<Vec<_>>(), ["c22001", "c3f9a02b1", "c3f9a02b2", "c3f9a02b3"]);
        assert_eq!(cells.get("c3f9a02b1").unwrap().start_refused.as_deref(), Some("on GPU 1, the group's"));
        assert_eq!(cells.get("c22001").unwrap().start_refused, None, "no word is no refusal");
        assert_eq!(cells.get("c3f9a02b2").unwrap().start_refused, None, "negative: a number is no words");
        assert_eq!(cells.get("c3f9a02b3").unwrap().start_refused, None, "negative: blank is no words");
        assert_eq!(cells.get("c22001").unwrap().config, json!({"MODEL_NAME": "m", "RUNNER": "3"}));
        assert_eq!(cells.get("c3f9a02b1").unwrap().model_path, "");
        assert_eq!(KnownCells::clean(Some(&json!({"no": "list"}))), None);
        assert_eq!(KnownCells::clean(None), None);
        // Negative: a list of before, by port, is no list — not a list of cells named by numbers.
        assert_eq!(KnownCells::clean(Some(&json!([{"port": 22001, "config": {}}]))), None);
    }
}
