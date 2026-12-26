//! The strip over the engine IDs (#760) on one made-up machine: `box`, with three versions of the engine `sierra`, which the program's code does not
//! describe, an engine ID on each and four builds.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

#[path = "tests/back/tests.rs"]
mod back;
#[path = "tests/moving/tests.rs"]
mod moving;
#[path = "tests/named/tests.rs"]
mod named;
#[path = "tests/removing/tests.rs"]
mod removing;
#[path = "tests/restart/tests.rs"]
mod restart_cases;
#[path = "tests/told/tests.rs"]
mod told;

use super::*;
use crate::domain::param_groups::ParamGroups;
use crate::tests::{HandClock, TestApp, TestFolder};
use std::sync::Arc;

/// On E1 (0.8.0), with a kind of KV cache that 0.10.0 has no command for.
const NIGHT: &str = "c0a1b2c3d";
/// On E1 (0.8.0): on 0.10.0 it is the build `NEW` is.
const DAY: &str = "c1a1b2c3d";
/// On E3 (0.6.0).
const DAWN: &str = "c2a1b2c3d";
/// On E2 (0.10.0), the newest.
const NEW: &str = "c3a1b2c3d";

struct Yard {
    _folder: TestFolder,
    app: Arc<App>,
    clock: Arc<HandClock>,
}

impl Yard {
    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let clock = HandClock::at(5_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let config = |file: &str| json!({"RUNNER": "sierra", "MODEL_FILE": file});
        let build = |id: &str, number: &str, label: &str, values: Value| {
            json!({"id": id, "hostId": "box", "engineId": number, "label": label, "config": config("Org/M-GGUF/Q4/m.gguf"),
                   "values": values, "createdAt": 100, "updatedAt": 200})
        };
        app.admin.saving(|doc| {
            let ids = [Self::id("E1", "0.8.0", 2), Self::id("E2", "0.10.0", 1), Self::id("E3", "0.6.0", 3)];
            doc.insert("engineIds".to_string(), json!({"next": 4, "ids": ids}));
            let groups: serde_json::Map<String, Value> =
                ParamGroups::seed_rows().into_iter().map(|row| (row["id"].as_str().unwrap().to_string(), row)).collect();
            doc.insert("paramGroups".to_string(), json!({"groups": groups, "order": ParamGroups::SEED}));
            doc.insert("paramEntries".to_string(), Self::aliases());
            let mut topology = Topology::of(doc);
            topology.hosts().insert("box".to_string(), Self::machine("Box", &["0.6.0", "0.8.0", "0.10.0"]));
            topology.put_slot(NIGHT, build(NIGHT, "E1", "Night shift", json!({"u-ctx": "4096", "u-kv": "q8_0"})));
            topology.put_slot(DAY, build(DAY, "E1", "Day shift", json!({"u-ctx": "8192"})));
            topology.put_slot(DAWN, build(DAWN, "E3", "Dawn shift", json!({"u-ctx": "2048"})));
            topology.put_slot(NEW, build(NEW, "E2", "New shift", json!({"u-ctx": "8192"})));
        });
        Self { _folder: folder, app, clock }
    }

    fn id(number: &str, version: &str, place: i64) -> Value {
        json!({"number": number, "rowId": Self::key(number), "name": null, "engine": "sierra", "version": {"kind": "exact", "value": version},
               "place": place, "launch": {"command": "{home}/serve --host {host} --port {port} --model {model} {commands}", "health": "/health"}})
    }

    /// The key of the row that had `number` first.
    fn key(number: &str) -> String {
        format!("r-{:0>16}", number.to_lowercase())
    }

    fn aliases() -> Value {
        let group = ParamGroups::SEED[0];
        let words = |flag: &str| json!({"words": [flag, "{v}"]});
        let kv = json!({"words": ["--kv", "{v}"], "choices": ["f16", "q8_0"]});
        json!({
            "u-ctx": {"id": "u-ctx", "name": "Window", "comment": "How long a talk it holds.", "group": group, "place": 1, "role": null,
                      "template": {"type": "number", "integer": true}, "commands": {"E1": words("--ctx"), "E2": words("--context"), "E3": words("-c")}},
            "u-kv": {"id": "u-kv", "name": "KV kind", "comment": "What the talk is kept in.", "group": group, "place": 2, "role": null,
                     "template": {"type": "list"}, "commands": {"E1": kv, "E3": kv}},
        })
    }

    /// The record of a machine with `versions` of `sierra` whole.
    fn machine(name: &str, versions: &[&str]) -> Value {
        let row = |version: &&str| json!({"engine": "sierra", "version": version, "state": "installed", "path": format!("/home/u/engines/sierra/{version}"), "sizeBytes": 300});
        json!({"id": name.to_lowercase(), "name": name, "scoutVersion": "2.80.0", "lastSeen": 5_000,
               "installedEngines": versions.iter().map(row).collect::<Vec<_>>()})
    }

    fn moves(&self) -> EngineMoves<'_> {
        EngineMoves::of(&self.app)
    }

    /// The whole document, as its file would have it.
    fn text(&self) -> String {
        self.app.admin.read(|doc| serde_json::to_string(doc).unwrap())
    }

    fn slot(&self, cell: &str) -> Value {
        self.app.admin.change(|doc| Topology::of(doc).slot(cell))
    }

    fn change(&self, cell: &str, edit: impl FnOnce(&mut Value)) {
        self.app.admin.saving(|doc| edit(Topology::of(doc).find_slot(cell).unwrap()));
    }

    fn put_on(&self, cell: &str, number: &str) {
        self.change(cell, |slot| Coerce::put(slot, "engineId", json!(number)));
    }

    /// Writes once, or not at all.
    fn writes(&self) -> usize {
        self.app.admin.store().replacements()
    }

    /// Engine ID `number` as a page saw it.
    fn seen(number: &str, version: &str) -> Value {
        json!({"number": number, "rowId": Self::key(number), "version": version})
    }

    /// The request to move `cells` to 0.10.0, with what the window of `preview` said of each.
    fn request(&self, cells: &[&str]) -> Value {
        self.request_to(Self::seen("E2", "0.10.0"), cells)
    }

    /// The same to engine ID `to`, on the newest version.
    fn request_to(&self, to: Value, cells: &[&str]) -> Value {
        let plan = self.moves().preview(&json!({"engine": "sierra", "to": to})).unwrap();
        let builds: Vec<Value> = cells
            .iter()
            .map(|cell| {
                let row = plan["builds"].as_array().unwrap().iter().find(|row| row["cellId"] == *cell).unwrap();
                let aliases = |key: &str| row[key].as_array().unwrap().iter().map(|one| one["alias"].clone()).collect::<Vec<_>>();
                json!({"cellId": cell, "rowId": row["from"]["rowId"], "lost": aliases("lost"), "woken": aliases("woken"), "same": row["same"]["cellId"]})
            })
            .collect();
        json!({"engine": "sierra", "to": plan["to"], "newest": to["version"], "builds": builds})
    }

    fn moved(&self, cells: &[&str]) -> Value {
        self.moves().go(&self.request(cells)).unwrap();
        self.told()
    }

    /// What `GET /api/engine-moves` says of the engine.
    fn told(&self) -> Value {
        let said = self.moves().state().unwrap();
        said["engines"].as_array().unwrap().iter().find(|engine| engine["engine"] == "sierra").cloned().unwrap()
    }

    /// What it says of one version of the engine.
    fn version(&self, version: &str) -> Value {
        self.told()["versions"].as_array().unwrap().iter().find(|one| one["version"] == version).cloned().unwrap()
    }

    /// The builds it names as gone from a version and got ready nowhere since.
    fn left(&self, version: &str) -> Vec<String> {
        self.version(version)["left"].as_array().unwrap().iter().map(|build| Coerce::text(build.get("cellId"))).collect()
    }

    /// The key a refusal is said by, and what it names.
    fn refusal(said: Result<Value, AppError>) -> (u16, &'static str, BTreeMap<String, String>) {
        let refused = said.unwrap_err();
        let said = refused.said.unwrap_or_else(|| panic!("a refusal the page can say: {}", refused.message));
        (refused.status, said.key, said.params)
    }
}

/// A caravan of before this one opens a document with the key and writes it: what a program does not know stays as it was. Rolled back to such a one and
/// forward again, the last move is still there to take back.
#[test]
fn a_caravan_that_does_not_know_a_key_of_the_document_keeps_it_through_its_own_writes() {
    let folder = TestFolder::new("moves-unknown-key");
    let unknown = json!({"sierra": {"last": {"at": 1}}, "tango": [1, 2]});
    let app = TestApp::over(&folder.path, &[]);
    app.admin.saving(|doc| doc.insert("engineMovesOfAnotherRelease".to_string(), unknown.clone()));
    app.admin.save().unwrap();
    drop(app);
    let app = TestApp::over(&folder.path, &[]);
    app.admin.saving(|doc| Topology::of(doc).put_slot(NIGHT, json!({"id": NIGHT, "hostId": "box"})));
    assert!(app.admin.save().unwrap(), "the condition: it wrote the document");
    drop(app);
    let app = TestApp::over(&folder.path, &[]);
    assert_eq!(app.admin.read(|doc| doc["engineMovesOfAnotherRelease"].clone()), unknown);
}

/// What is kept of a move and does not read is not nothing: it could no more be taken back, and the next move would write over it.
#[test]
fn a_record_that_does_not_read_refuses_and_stays() {
    let yard = Yard::new("moves-unread");
    let request = yard.request(&[DAY]);
    let restarts = |phase: &str| {
        json!({"restarts": [{"cellId": NIGHT, "hostId": "box", "output": "x", "name": "Night shift", "to": Yard::seen("E2", "0.10.0"),
                             "place": {}, "tries": 0, "after": null, "phase": phase, "silent": false}]})
    };
    let put = |kept: Value| yard.app.admin.saving(|doc| doc.insert("engineMoves".to_string(), json!({"sierra": kept})));
    put(restarts("queued"));
    assert_eq!(yard.told()["restarts"][0]["phase"], "queued", "negative: a step that is one reads");
    for broken in [
        restarts("stoping"),
        json!({"last": {"at": "soon"}}),
        json!({"removal": []}),
        json!({"hidden": 7}),
        json!({"last": {"at": 1, "to": {}, "builds": []}}),
    ] {
        put(broken);
        let before = yard.text();
        for said in
            [yard.moves().state(), yard.moves().go(&request), yard.moves().strip(&json!({"engine": "sierra", "hide": "0.10.0"}))]
        {
            let refused = said.unwrap_err();
            assert_eq!(refused.status, 500);
            assert!(refused.message.contains("moves of sierra does not read"), "{}", refused.message);
        }
        assert_eq!(yard.text(), before);
    }
}

/// Only an administrator moves builds and removes versions; an account that only reads sees what the strip says, and an agent has no door here.
#[test]
fn only_an_administrator_writes_here() {
    use crate::web::access::RouteAccess;
    for path in crate::routes::engine_moves::EngineMoveRoutes::ROUTES.post.iter().map(|(path, _)| *path) {
        assert!(RouteAccess::role_may("admin", "POST", path), "{path}");
        assert!(!RouteAccess::role_may("viewer", "POST", path), "{path}");
    }
    assert!(RouteAccess::role_may("viewer", "GET", "/api/engine-moves"));
}
