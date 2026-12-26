//! The card a build's row names (`gpuName` of `/api/topology`, issue #653): the cards it works on, or the ones its start goes to. It was the
//! first card of the machine for every build, and an agent that chose a machine by this list was told another card than the build is on. Two
//! readers share the words of this file: the rows of the builds say where a start goes (`TopologyServer`), and the machine's row puts the cards
//! a working build was found on over it (`TopologyNodes::bind_servers`).

use crate::app::App;
use crate::domain::build_fields::BuildFields;
use crate::domain::on_demand::OnDemandGroup;
use crate::domain::runner::RunCards;
use crate::fleet::on_demand::OnDemandGroups;
use crate::paths::HostIds;
use crate::store::base::Document;
use rules::Coerce;
use serde_json::Value;
use std::collections::BTreeMap;

/// The cards of a machine by their numbers on the board, each by the name its report gives it.
pub(super) struct CardNames(BTreeMap<u32, String>);

impl CardNames {
    /// The cards of a machine's record.
    pub(super) fn of(gpus: &[Value]) -> Self {
        let named = gpus.iter().filter_map(|gpu| {
            let card = Coerce::strip(&Coerce::str_of(gpu.get("index"))).parse::<u32>().ok()?;
            Some((card, Coerce::text(gpu.get("name"))))
        });
        Self(named.collect())
    }

    /// The names of `cards` in the order of their numbers, « + » between them; "" for no card. A card the machine has not is named by nothing.
    pub(super) fn of_cards(&self, cards: &[u32]) -> String {
        let names = self.0.iter().filter(|(card, _)| cards.contains(card)).map(|(_, name)| name.as_str());
        names.collect::<Vec<_>>().join(" + ")
    }

    /// The names of the cards a start goes to. Where nobody can tell them, the card of a machine of one; a machine of more names none: an
    /// empty word says that, and the name of another card says what is not so.
    fn of_start(&self, start: &RunCards) -> String {
        let machine: Vec<u32> = self.0.keys().copied().collect();
        match start.on(&machine) {
            Some(cards) => self.of_cards(&cards),
            None if machine.len() == 1 => self.of_cards(&machine),
            None => String::new(),
        }
    }
}

/// Where the starts of the kept builds go: the on-demand groups as one reading of the document has them, over the settings of each build.
pub(super) struct StartCards<'app> {
    app: &'app App,
    groups: Vec<OnDemandGroup>,
}

impl<'app> StartCards<'app> {
    /// The reading of `doc`. A group's record that does not read places no build.
    pub(super) fn read(app: &'app App, doc: &Document) -> Self {
        let kept = doc.get("topology").and_then(|topology| topology.get(OnDemandGroups::SECTION)).and_then(Value::as_object);
        let groups = kept.into_iter().flatten().filter_map(|(id, record)| OnDemandGroup::read(id, record).ok()).collect();
        Self { app, groups }
    }

    /// The card the row of `cell` says before its processes say it: where a start of its build `slot` goes on the `machine` of that record.
    pub(super) fn name(&self, cell: &str, slot: Option<&Value>, machine: &Value) -> String {
        let gpus = machine.get("gpus").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        // absent-ok: a cell no build is kept for has no settings to tell its card by.
        let start = slot.map_or(RunCards::Unsaid, |slot| self.of(cell, slot));
        CardNames::of(gpus).of_start(&start)
    }

    /// Where a start of the build `slot` of `cell` goes: to the card of its on-demand group — of a group of two cards, to the one the group
    /// last put it on (`OnDemandGroups::placed_slot`) —, else where its runner reads it off its settings (`Runner::cards`). A cell with no
    /// settings yet has no start to tell it by.
    fn of(&self, cell: &str, slot: &Value) -> RunCards {
        let host = HostIds::canonical(&Coerce::text(slot.get("hostId")));
        let mut groups = self.groups.iter().filter(|group| group.host == host);
        let group = groups.find(|group| group.cells.iter().any(|other| other == cell));
        if let Some([card]) = group.map(OnDemandGroup::cards) {
            return RunCards::Named(vec![*card]);
        }
        let placed = group.map(|_| OnDemandGroups::of(self.app).placed_slot(cell, slot));
        let config = placed.as_ref().unwrap_or(slot).get("config").map_or_else(BuildFields::new, BuildFields::of_value);
        if config.is_empty() {
            return RunCards::Unsaid;
        }
        self.app.runners.for_config(&config).cards(&config)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::fleet::on_demand::OnDemandGroups;
    use crate::fleet::reports::FleetReads;
    use crate::store::topology::Topology;
    use crate::tests::{HandClock, TestApp, TestFolder};
    use crate::topology::nodes::TopologyNodes;
    use crate::topology::server::TopologyServer;
    use rules::Coerce;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    const FIRST: &str = "NVIDIA GeForce RTX 3090";
    const SECOND: &str = "NVIDIA GeForce RTX 5090";
    const BOTH: &str = "NVIDIA GeForce RTX 3090 + NVIDIA GeForce RTX 5090";
    const NONE: &str = "";

    /// What the scout of the machine `box` says of it: its first `cards` cards, its cells, and the processes on the cards as
    /// `(pid, the card)`.
    fn report(app: &App, cards: usize, nodes: &[Value], held: &[(i64, u32)]) {
        let gpus: Vec<Value> = [FIRST, SECOND]
            .iter()
            .take(cards)
            .enumerate()
            .map(|(index, name)| json!({"index": index.to_string(), "uuid": format!("GPU-{index}"), "name": name}))
            .collect();
        let apps: Vec<Value> =
            held.iter().map(|(pid, card)| json!({"gpuUuid": format!("GPU-{card}"), "pid": pid, "usedMiB": 900})).collect();
        let host = json!({"id": "box", "name": "box", "ip": "10.0.0.7"});
        let said = json!({"host": host, "gpus": gpus, "llamaNodes": nodes, "computeApps": apps});
        FleetReads::of(app).record(&said, false).unwrap();
    }

    /// A build of `box` of these settings.
    fn build(app: &App, cell: &str, config: Value) {
        app.admin.saving(|doc| Topology::of(doc).put_slot(cell, json!({"hostId": "box", "config": config})));
    }

    /// The card each row of the board names, by its cell: read the way `/api/topology` reads it, the machines with their builds.
    fn named(app: &App) -> BTreeMap<String, String> {
        let server = TopologyServer::of(app).state();
        let machines = TopologyNodes::of(app).rows(&server, &FleetReads::of(app).hosts());
        let rows = machines.iter().flat_map(|machine| Coerce::list(machine.get("servers")));
        rows.map(|row| (Coerce::text(row.get("cellId")), row["gpuName"].as_str().unwrap().to_string())).collect()
    }

    fn expected(rows: &[(&str, &str)]) -> BTreeMap<String, String> {
        rows.iter().map(|(cell, name)| ((*cell).to_string(), (*name).to_string())).collect()
    }

    fn llama(device: &str) -> Value {
        json!({"MODEL_FILE": "a/b.gguf", "DEVICE": device})
    }

    /// A build that works names the cards its processes are on, whatever its settings say; both cards by their numbers; and none where its
    /// processes are on no card: it works in the machine's memory. The first card of the machine was named for every one of them.
    #[test]
    fn a_working_build_names_the_cards_its_processes_are_on() {
        let folder = TestFolder::new("card-names-working");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let up =
            |cell: &str, pids: &[i64]| json!({"id": cell, "running": true, "phase": "running", "pid": pids[0], "pids": pids});
        for (cell, config) in [
            ("c22001", llama("CUDA0")),
            ("c22002", llama("CUDA0,CUDA1")),
            ("c22003", json!({"MODEL_FILE": "a/b.gguf", "N_GPU_LAYERS": "0"})),
            ("c22004", llama("CUDA1")),
        ] {
            build(&app, cell, config);
        }
        let nodes = [up("c22001", &[10]), up("c22002", &[20, 21]), up("c22003", &[30]), up("c22004", &[40]), up("c22005", &[50])];
        report(&app, 2, &nodes, &[(10, 1), (20, 1), (21, 0), (50, 0), (99, 0)]);
        let said = [("c22001", SECOND), ("c22002", BOTH), ("c22003", NONE), ("c22004", NONE), ("c22005", FIRST)];
        assert_eq!(named(&app), expected(&said), "c22005 is a process no build of the board is kept for");
    }

    /// Until a process holds a card, the build names the card its start goes to. Once it holds one, even during loading,
    /// the process tells which card it is on.
    #[test]
    fn a_build_on_its_way_names_the_card_its_start_goes_to() {
        let folder = TestFolder::new("card-names-coming");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let cells = ["c22001", "c22002", "c22003", "c22004", "c22005", "c22006"];
        for cell in cells {
            build(&app, cell, llama("CUDA1"));
        }
        let nodes = [
            json!({"id": "c22001", "running": false, "phase": "loading"}),
            json!({"id": "c22002", "running": false, "phase": "downloading"}),
            json!({"id": "c22003", "running": true, "phase": "running", "pid": 30, "listening": false}),
            json!({"id": "c22004", "running": false, "phase": "error", "lastError": "no memory"}),
            json!({"id": "c22005", "running": true, "phase": "running", "pid": 50}),
            json!({"id": "c22006", "running": false, "phase": "loading", "pid": 60, "pids": [60]}),
        ];
        report(&app, 2, &nodes, &[(50, 0), (60, 0)]);
        let second = |cell: &str| (cell.to_string(), SECOND.to_string());
        let mut said: BTreeMap<String, String> = cells.iter().map(|cell| second(cell)).collect();
        said.insert("c22005".to_string(), FIRST.to_string());
        said.insert("c22006".to_string(), FIRST.to_string());
        assert_eq!(named(&app), said, "both the working and the loading process hold the other card");
        app.admin.save().unwrap();
        drop(app);
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(2000));
        assert_eq!(named(&app)["c22005"], SECOND, "the controller started again: not heard yet, by its settings");
    }

    /// A build that stands names the card its settings name: the engine's devices, the card its `ENV` pins, or the first card for an engine
    /// of one card with no pin, as its start goes there. Every card where llama.cpp is told none, for it takes them all; none for a
    /// start in the machine's memory, and none — never the first card — where nobody can tell.
    #[test]
    fn a_standing_build_names_the_card_of_its_settings() {
        let folder = TestFolder::new("card-names-standing");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let vllm = |env: &str| json!({"RUNNER": "vllm", "MODEL_FILE": "a/b", "ENV": env});
        let own = |env: &str| json!({"RUNNER": "custom", "COMMAND": "python3 serve.py", "ENV": env});
        for (cell, config) in [
            ("c22001", llama("CUDA1")),
            ("c22002", llama("CUDA1,CUDA0")),
            ("c22003", llama("")),
            ("c22004", json!({"MODEL_FILE": "a/b.gguf", "DEVICE": "CUDA1", "N_GPU_LAYERS": "0"})),
            ("c22005", vllm("CUDA_VISIBLE_DEVICES=1")),
            ("c22006", vllm("")),
            ("c22007", own("CUDA_VISIBLE_DEVICES=1")),
            ("c22008", own("CUDA_VISIBLE_DEVICES=")),
            ("c22009", own("")),
            ("c22010", json!({})),
        ] {
            build(&app, cell, config);
        }
        report(&app, 2, &[], &[(99, 0)]);
        let said = [
            ("c22001", SECOND),
            ("c22002", BOTH),
            ("c22003", BOTH),
            ("c22004", NONE),
            ("c22005", SECOND),
            ("c22006", FIRST),
            ("c22007", SECOND),
            ("c22008", NONE),
            ("c22009", NONE),
            ("c22010", NONE),
        ];
        assert_eq!(named(&app), expected(&said), "c22009 is a command of one's own, c22010 has no settings yet");
        for gone in ["c22001", "c22002", "c22005", "c22007"] {
            app.admin.saving(|doc| drop(Topology::of(doc).slots().remove(gone)));
        }
        report(&app, 1, &[], &[]);
        let said =
            [("c22003", FIRST), ("c22004", NONE), ("c22006", FIRST), ("c22008", NONE), ("c22009", FIRST), ("c22010", FIRST)];
        assert_eq!(named(&app), expected(&said), "a machine of one card has no other to be on");
        report(&app, 0, &[], &[]);
        assert!(named(&app).values().all(String::is_empty), "negative: a machine that named no card");
    }

    /// A build of an on-demand group names the group's card, not the one of its settings: the group starts it there. In a group of two
    /// cards it is the one its group last put it on, and before that its settings' own; a pair is both. Out of the group, or on a
    /// machine the group is not of, its settings again.
    #[test]
    fn a_build_of_a_group_names_the_card_of_its_group() {
        let folder = TestFolder::new("card-names-group");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        build(&app, "c22001", llama("CUDA0"));
        build(&app, "c22002", llama("CUDA0"));
        build(&app, "c22003", llama("CUDA0,CUDA1"));
        report(&app, 2, &[], &[]);
        let group = |host: &str, cards: Value, cells: &[&str]| {
            let record =
                json!({"hostId": host, "cards": cards, "cellIds": cells, "sliceMinutes": 5, "waitSeconds": 10, "createdAt": 1});
            app.admin.saving(|doc| {
                drop(Topology::of(doc).named(OnDemandGroups::SECTION).insert("g0a1b2c3d".to_string(), record));
            });
        };
        let placed = |cell: &str, card: u32| {
            app.admin.saving(|doc| Coerce::put(Topology::of(doc).find_slot(cell).unwrap(), OnDemandGroups::PLACED, json!(card)));
        };
        group("box", json!([1]), &["c22001"]);
        let rows = |first: &str, second: &str| expected(&[("c22001", first), ("c22002", second), ("c22003", BOTH)]);
        assert_eq!(named(&app), rows(SECOND, FIRST), "never started there yet; the other is in no group");
        group("box", json!([0, 1]), &["c22001", "c22002", "c22003"]);
        placed("c22001", 1);
        assert_eq!(named(&app), rows(SECOND, FIRST), "put on GPU 1; not put anywhere yet");
        group("box", json!([1]), &["c22002"]);
        assert_eq!(named(&app), rows(FIRST, SECOND), "out of the group, by its settings");
        group("other", json!([1]), &["c22002"]);
        assert_eq!(named(&app), rows(FIRST, FIRST), "negative: a group of another machine");
    }
}
