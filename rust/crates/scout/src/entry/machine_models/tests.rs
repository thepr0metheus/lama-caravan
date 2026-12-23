//! What the machine's list says of a model while its cells load (issue #751): cells of the test's own, each a real process that only sleeps.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::cells::ready::ReadyNote;
use crate::tests::{HandClock, TestCells, TestFolder};
use rules::RunReady;
use std::net::TcpListener;
use std::time::Duration;

/// The models of a machine whose controller answers nobody.
struct Rig {
    // The folder stands until the test ends.
    _folder: TestFolder,
    cells: Arc<Cells>,
    models: MachineModels,
}

impl Rig {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(&format!("models-{name}"));
        let TestCells { state, cells } = TestCells::of(&folder, "http://127.0.0.1:9");
        let autostart = Arc::new(Autostart::new(Arc::clone(&state), Arc::clone(&cells), HandClock::at(1_000)));
        let models =
            MachineModels::new(Arc::clone(&cells), autostart, Arc::clone(&cells.config), Arc::new(KnownCells::new(state)));
        Self { _folder: folder, cells, models }
    }

    /// Starts a cell of the model `model` and waits for its process and its record.
    fn started(&self, cell: &str, model: &str) -> Arc<Cell> {
        // A port nobody holds: the listener lets it go at once.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let payload = json!({"cellId": cell, "ports": {"base": port, "upper": port}, "cellKind": "command", "command": "exec sleep 30",
            "shellLine": "exec sleep 30", "healthPath": "/health", "modelFiles": [], "config": {"MODEL_NAME": model, "RUNNER": "custom"},
            "cacheModels": false});
        let taken = Cells::start(&self.cells, payload.as_object().unwrap().clone()).unwrap();
        assert_eq!(taken["ok"], true, "the start is taken: {taken}");
        let found = self.cells.table.at(cell);
        for _ in 0..1000 {
            if found.process.own_run().is_some() && !self.cells.records.get(cell).is_empty() {
                return found;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the start never came to its process: {:?}", self.cells.table.startup(cell));
    }

    /// Its server answered its health, as the watch notes it.
    fn answers(cell: &Cell) {
        let (pid, _) = cell.process.own_run().unwrap();
        let figures = RunReady { at: 1_000, health_seconds: 3.0, vram_mib: None, ram_mib: None };
        cell.facts().ready = Some(ReadyNote { pid, figures });
    }

    /// What the list says of `model`: its state, whether it loads, and the same of each copy, by the cells' ids.
    fn said(&self, model: &str) -> Value {
        let list = self.models.listing();
        let row = list.iter().find(|row| row["id"] == model).unwrap_or_else(|| panic!("{model} is not listed: {list:?}"));
        let copies: Vec<Value> = row["caravan"]["copies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|copy| json!([copy["id"], copy["state"], copy.get("loading")]))
            .collect();
        json!([row["caravan"]["state"], row["caravan"].get("loading"), copies])
    }
}

#[test]
fn a_model_loads_until_one_of_its_copies_answers() {
    let rig = Rig::new("loads");
    let first = rig.started("c0a1b2c3d", "gemma");
    assert_eq!(rig.said("gemma"), json!(["running", true, [["c0a1b2c3d", "running", true]]]), "one copy, on its way");
    let second = rig.started("c0a1b2c3e", "gemma");
    let both = json!(["running", true, [["c0a1b2c3d", "running", true], ["c0a1b2c3e", "running", true]]]);
    assert_eq!(rig.said("gemma"), both, "two copies, neither answers");
    Rig::answers(&first);
    assert_eq!(
        rig.said("gemma"),
        json!(["running", null, [["c0a1b2c3d", "running", null], ["c0a1b2c3e", "running", true]]]),
        "one copy answers: the model is served, and the other copy still says it loads"
    );
    Rig::answers(&second);
    let served = json!(["running", null, [["c0a1b2c3d", "running", null], ["c0a1b2c3e", "running", null]]]);
    assert_eq!(rig.said("gemma"), served);
    for cell in [first, second] {
        cell.process.stop();
    }
}
