//! What the board's picture says of the next request of each pool, on a controller of the test's own: the machine `hotel` of one card, a group
//! of three assemblies on it — one stands on the card, one waits off it, one no card takes — and one assembly of no group. The proxy's word is
//! written as its state file.

use super::*;
use crate::cloud::pools::PoolDesk;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::on_demand::OnDemandGroups;
use crate::fleet::reports::FleetReads;
use crate::fleet::server_cells::ServerCells;
use crate::tests::{HandClock, TestApp, TestFolder};
use crate::topology::TopologyState;
use os::clock::Clock;
use serde_json::Map;
use std::path::Path;
use std::sync::Arc;

/// Cell and model, in the order of the group; the last is of no group.
const CELLS: [(&str, &str); 4] =
    [("c0a1b2c30", "on-card"), ("c0a1b2c31", "parked"), ("c0a1b2c32", "too-big"), ("c0a1b2c33", "lone")];
const UP: [&str; 2] = ["on-card", "lone"];

struct Board {
    _folder: TestFolder,
    app: Arc<App>,
    clock: Arc<HandClock>,
}

impl Board {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(&format!("next-row-{name}"));
        let clock = HandClock::at(1_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let board = Self { _folder: folder, app, clock };
        board.report(&UP, None);
        for (cell, model) in CELLS {
            let config = json!({"MODEL_FILE": format!("proton/{model}.gguf"), "MODEL_NAME": model});
            ServerCells::of(&board.app).fixture_slot("hotel", cell, Some(&config), None, None).unwrap();
        }
        // The last run of one took more than the card has.
        board.report(&["too-big"], Some(40_000));
        let groups = OnDemandGroups::of(&board.app);
        let ids: Vec<&str> = CELLS[..3].iter().map(|(cell, _)| *cell).collect();
        groups.create(&json!({"hostId": "hotel", "cards": [0], "cellIds": ids})).unwrap();
        board.report(&["on-card"], None);
        let id = groups.list("hotel").unwrap()["groups"][0]["id"].clone();
        groups.switch(&json!({"groupId": id, "on": true})).unwrap();
        board.report(&UP, None);
        Self::write(
            &board.app.paths.agent_proxy_config_file,
            &json!({"routes": [], "routers": [{"id": "router:default", "outputs": []}]}),
        );
        board
    }

    fn write(path: &Path, said: &Value) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, said.to_string()).unwrap();
    }

    /// The machine reports now: these models run, the first of them measured at `held` MiB of the card.
    fn report(&self, up: &[&str], held: Option<i64>) {
        let entry = |(cell, model): &(&str, &str)| {
            let state = if up.contains(model) { "running" } else { "stopped" };
            json!({"id": model, "caravan": {"state": state, "slots": 1, "busy": 0, "copies": [{"id": cell, "port": 22_001, "state": state, "slots": 1, "busy": 0}]}})
        };
        let node = |(cell, _): &(&str, &str)| {
            let ready =
                held.map(|mib| json!({"at": 900, "healthSeconds": 30.0, "vramMiB": [{"card": 0, "mib": mib}], "ramMiB": 1_000}));
            json!({"id": cell, "running": true, "phase": "running", "pid": 7, "uptimeSec": 30, "ready": ready})
        };
        let payload = json!({
            "host": {"id": "hotel", "name": "hotel", "ip": "10.0.0.5"}, "agentUrl": "http://10.0.0.5:18091",
            "gpus": [{"index": 0, "name": "NVIDIA GeForce RTX 5090", "memoryTotalMiB": 32_607}],
            "cpu": {"ram": {"usedGb": 10.0, "totalGb": 64}}, "modelCache": {"keep": 1, "work": {"dir": "/nvme/work", "chosen": true}},
            "llamaNodes": CELLS.iter().filter(|(_, model)| up.contains(model)).map(node).collect::<Vec<_>>(),
            "entryModels": CELLS.iter().map(entry).collect::<Vec<_>>(),
        });
        FleetReads::of(&self.app).record(&payload, false).unwrap();
    }

    /// A pool of these models, and the order the proxy goes through its rows: every one of them, unless `reasons` say another.
    fn pool(&self, models: &[&str]) {
        let step = |model: &&str| json!({"id": format!("to-{model}"), "output": MachineOutputs::output_id("hotel", model), "outputName":model});
        let steps: Vec<Value> = models.iter().map(step).collect();
        Self::write(
            &self.app.paths.cloud_providers_file,
            &json!({"accounts": [], "pools": [{"id": "p", "name": "p", "steps": steps}]}),
        );
        self.fit(models);
    }

    /// The proxy's word now: every one of these rows may take the next request, in this order.
    fn fit(&self, models: &[&str]) {
        let ids: Vec<String> = models.iter().map(|model| format!("to-{model}")).collect();
        let reasons: Map<String, Value> = ids.iter().map(|id| (id.clone(), json!("ready"))).collect();
        self.proxy(&json!({"p": {"order": ids, "reasons": reasons}}));
    }

    /// The controller ends and starts again over the same files: it holds the machine's record, and has not heard the machine.
    fn restart(&mut self) {
        self.app.admin.save().unwrap();
        self.app = TestApp::with_clock(&self._folder.path, &[], self.clock.clone());
    }

    /// The proxy's word now.
    fn proxy(&self, next: &Value) {
        Self::write(&self.app.paths.agent_proxy_state_file, &json!({"time": self.clock.epoch(), "agents": {}, "nextRows": next}));
    }

    fn next(&self) -> Value {
        TopologyState::of(&self.app).state(false).unwrap()["poolsRuntime"]["next"]["p"].clone()
    }

    /// One picture of the board: who takes the pool's next request, and what a page edits the pool by — its version, the models a row may be cabled to,
    /// and the file they are saved in.
    fn drawn(&self) -> (Value, (Value, Vec<String>, Vec<u8>)) {
        let top = TopologyState::of(&self.app).state(false).unwrap();
        let outputs = top["routers"][0]["outputs"].as_array().unwrap().iter().map(|output| Coerce::text(output.get("id")));
        let models = outputs.filter(|id| id.starts_with("mm:")).collect();
        let file = std::fs::read(&self.app.paths.cloud_providers_file).unwrap();
        (top["poolsRuntime"]["next"]["p"]["answer"].clone(), (top["pools"][0]["revision"].clone(), models, file))
    }

    /// Who takes the pool's next request: a row, nobody, or why it is not known.
    fn answer(&self) -> String {
        let said = self.next();
        match said["answer"].as_str() {
            Some("row") => said["stepId"].as_str().unwrap().to_string(),
            Some("unknown") => format!("unknown: {}", said["why"].as_str().unwrap()),
            other => other.unwrap_or_default().to_string(),
        }
    }
}

#[test]
fn the_first_row_of_the_proxys_order_takes_the_next_request() {
    let board = Board::new("first");
    board.pool(&["lone", "on-card"]);
    let reasons = json!({"to-lone": "ready", "to-on-card": "ready"});
    assert_eq!(board.next(), json!({"answer": "row", "stepId": "to-lone", "reasons": reasons}));
    let reasons = json!({"to-lone": "disabled", "to-on-card": "busy"});
    board.proxy(&json!({"p": {"order": ["to-on-card"], "reasons": reasons}}));
    assert_eq!(board.next(), json!({"answer": "row", "stepId": "to-on-card", "reasons": reasons}));
    let reasons = json!({"to-lone": "stopped", "to-on-card": "turned_away"});
    board.proxy(&json!({"p": {"order": [], "reasons": reasons}}));
    assert_eq!(board.next(), json!({"answer": "nobody", "reasons": reasons}));
}

#[test]
fn what_nobody_knows_is_said_as_that() {
    let board = Board::new("unknown");
    board.pool(&["lone", "on-card"]);
    let reasons = json!({"to-lone": "unread", "to-on-card": "ready"});
    board.proxy(&json!({"p": {"order": ["to-lone", "to-on-card"], "reasons": reasons}}));
    let unread = json!({"answer": "unknown", "why": "limit_unread", "stepId": "to-lone", "reasons": reasons});
    assert_eq!(board.next(), unread, "whether that row serves only its provider could say");
    board.proxy(&json!({"p": {"order": ["to-on-card", "to-lone"], "reasons": reasons}}));
    assert_eq!(board.answer(), "to-on-card", "negative: a row before it serves whatever is left of that limit");
    board.clock.pass(15);
    assert_eq!(board.answer(), "to-on-card", "fifteen seconds of silence are still a word");
    board.clock.pass(1);
    assert_eq!(board.next(), json!({"answer": "unknown", "why": "proxy_silent"}));
    let state = TopologyState::of(&board.app).state(false).unwrap()["poolsRuntime"].clone();
    assert_eq!(state["available"], true, "negative: the last decisions stay the main board's for thirty");
    board.clock.pass(3_600);
    assert_eq!(board.answer(), "unknown: proxy_silent");
    board.proxy(&json!({}));
    assert_eq!(board.answer(), "unknown: not_counted", "a pool the proxy has not come to yet");
    std::fs::remove_file(&board.app.paths.agent_proxy_state_file).unwrap();
    assert_eq!(board.answer(), "unknown: proxy_silent", "no proxy ever wrote");
}

#[test]
fn a_model_no_card_of_its_group_takes_is_passed_over_before_a_request_asks_for_it() {
    let board = Board::new("no-card");
    board.pool(&["too-big", "parked"]);
    let reasons = json!({"to-too-big": "no_card", "to-parked": "ready"});
    assert_eq!(board.next(), json!({"answer": "row", "stepId": "to-parked", "reasons": reasons}));
    board.pool(&["too-big"]);
    assert_eq!(board.answer(), "nobody");
}

/// One off the card was waited for before #761, for as long as its queue let it: its group refuses it at once now, as the others.
#[test]
fn a_silent_machine_is_passed_over() {
    let board = Board::new("silent");
    for model in ["lone", "on-card", "parked"] {
        let row = format!("to-{model}");
        board.report(&UP, None);
        board.pool(&[model]);
        assert_eq!(board.answer(), row, "{model}: the machine reports");
        board.clock.pass(180);
        board.pool(&[model]);
        assert_eq!(board.answer(), row, "{model}: its last report still speaks");
        board.clock.pass(1);
        board.pool(&[model]);
        assert_eq!(board.answer(), "nobody", "{model}: silent");
    }
    board.pool(&["lone", "parked"]);
    let silent = json!({"to-lone": "machine_silent", "to-parked": "machine_silent"});
    assert_eq!(board.next()["reasons"], silent);
    // The proxy read the mark of the group a moment later: it has the row out of the order itself, and does not know why.
    board.proxy(&json!({"p": {"order": ["to-lone"], "reasons": {"to-lone": "ready", "to-parked": "turned_away"}}}));
    assert_eq!(board.next()["reasons"], silent);
    let reasons = json!({"to-lone": "disabled", "to-parked": "stopped"});
    board.proxy(&json!({"p": {"order": [], "reasons": reasons}}));
    assert_eq!(board.next()["reasons"], reasons, "a row out of the order for another cause keeps its word");
}

/// Who takes the next request is no part of the pool (#762): a page says with its edit which version of the pool it drew, and a silence that changed the
/// version would refuse an edit nobody else has made. The models of a silent machine stay on the board too: a page takes one that is gone from there
/// for a renamed one (`PoolEdits.rows`).
#[test]
fn a_silence_changes_who_takes_the_next_request_and_nothing_of_the_pool() {
    let board = Board::new("silent-version");
    let models = ["lone", "on-card", "parked"];
    let parked = || OnDemandSwitch::of(&board.app).marks()[&MachineOutputs::output_id("hotel", "parked")]["state"].clone();
    board.pool(&models);
    let (next, pool) = board.drawn();
    assert_eq!((next, parked(), pool.1.len()), (json!("row"), json!("held"), CELLS.len()));
    board.clock.pass(181);
    board.fit(&models);
    OnDemandSwitch::of(&board.app).tick();
    assert_eq!(parked(), "silent");
    assert_eq!(board.drawn(), (json!("nobody"), pool.clone()), "silent");
    board.report(&UP, None);
    assert_eq!(parked(), "held");
    assert_eq!(board.drawn(), (json!("row"), pool.clone()), "heard again");
    let named = |name: &str| PoolDesk::of(&board.app).save_pool(&json!({"id": "p", "name": name}), Some(&pool.0));
    assert_eq!(named("q").unwrap()["name"], "q", "an edit of what was drawn before the silence");
    assert_eq!(named("r").unwrap_err().status, 409, "negative: the version counts, and the edit before has changed it");
}

/// A record read from the file says no moment of a report, and such a machine is no `stale` one, however long it keeps silent: its silence
/// counts from the controller's start.
#[test]
fn a_machine_not_heard_since_the_controller_started_is_silent_once_as_long_passed() {
    for model in ["lone", "on-card", "parked"] {
        let heard = format!("to-{model}");
        let mut board = Board::new(&format!("restart-{model}"));
        board.clock.pass(3_600);
        board.restart();
        board.pool(&[model]);
        assert_eq!(board.answer(), heard, "{model}: its first report may be on its way");
        board.clock.pass(180);
        board.pool(&[model]);
        assert_eq!(board.answer(), heard, "{model}: as long as a last report speaks");
        board.clock.pass(1);
        board.pool(&[model]);
        assert_eq!(board.answer(), "nobody", "{model}: silent since the start");
        board.report(&UP, None);
        assert_eq!(board.answer(), heard, "{model}: negative: it reports again");
    }
}
