//! Two builds of one model on one machine (#772). One restarts, the other works: requests waited for the whole load of the first one, and the second stood idle.
use super::*;
use crate::fleet::machine_models::{MachineModels, MachineOutputs};

impl Yard {
    /// The report of `box`: its scout, and the copies its entry lists under `model`, each by its cell, its state and whether it loads.
    fn copies(&self, scout: &str, model: &str, copies: [(&str, &str, bool); 2]) {
        let rows =
            copies.map(|(id, state, loads)| MachineModels::with_loading(json!({"id": id, "state": state}), Some(&json!(loads))));
        self.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let host = &mut topology.hosts()["box"];
            host["scoutVersion"] = json!(scout);
            host["entryModels"] = json!([{"id": model, "copies": rows}]);
        });
    }

    /// Whether the requests for the model of the restart wait.
    fn waits(&self) -> bool {
        let mut marks = BTreeMap::new();
        self.moves().marks(&mut marks);
        marks.contains_key(&self.job().output)
    }
}

#[test]
fn requests_go_to_the_other_copy_as_soon_as_the_first_is_down() {
    let (works, loads, down) = (("running", false), ("running", true), ("stopped", false));
    let yard = Yard::running("beside");
    assert_eq!(yard.job().output, MachineOutputs::output_id("box", "m"), "the condition");
    for (why, phase, scout, model, one, other, waits) in [
        ("it answers still, and its machine may hand it one", "draining", "2.85.0", "m", works, works, true),
        ("its stop is on the way", "stopping", "2.85.0", "m", works, works, true),
        ("it is down", "starting", "2.85.0", "m", down, works, false),
        ("it loads", "loading", "2.85.0", "m", loads, works, false),
        ("it loads, and the scout of before hands it requests", "loading", "2.84.0", "m", loads, works, true),
        ("both load", "loading", "2.85.0", "m", loads, loads, true),
        ("both are down", "starting", "2.85.0", "m", down, down, true),
        ("only its own process of before is said to run", "starting", "2.85.0", "m", works, down, true),
        ("another model works", "loading", "2.85.0", "n", loads, works, true),
    ] {
        yard.phase(phase);
        yard.copies(scout, model, [(NIGHT, one.0, one.1), (DAY, other.0, other.1)]);
        assert_eq!(yard.waits(), waits, "{why}");
        assert!(yard.moves().check_talk(NIGHT).is_err(), "{why}: who writes to this very build waits for it");
        assert!(yard.moves().check_talk(DAY).is_ok(), "{why}");
    }
}
