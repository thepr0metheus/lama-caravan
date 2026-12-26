//! The board: what stands on it and who is wired to what.

use super::asked::Asked;
use crate::app::App;
use crate::board_layout::{ClientOrder, ServerOrder};
use crate::fleet::clients::ClientDesk;
use crate::topology::TopologyState;
use crate::topology::assignments::Assignments;
use crate::topology::version::BoardVersion;
use crate::web::{Exchange, Routes};
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// The routes.
pub struct TopologyRoutes;

impl TopologyRoutes {
    /// The table.
    pub const ROUTES: Routes = Routes {
        get: &[("/api/topology", Self::topology)],
        post: &[
            ("/api/topology/assignments", Self::assignments),
            ("/api/topology/agent-proxy-bind", Self::bind),
            ("/api/topology/client-alias", Self::client_alias),
            ("/api/topology/server-order", Self::server_order),
            ("/api/consumers/order", Self::client_order),
            ("/api/topology/agent-route/context", Self::route_context),
            ("/api/topology/agent-route/remove", Self::route_remove),
            ("/api/topology/agent-route/model", Self::route_model),
        ],
        delete: &[],
    };

    /// The board's picture, or 304 to a page that holds its version already (`If-None-Match`; issue #85: the live board was read
    /// every 1.9 s, 68 KB zipped a read, while a report changed it once in two or three reads). An account that is told less of it holds versions of
    /// its own (#772).
    fn topology(app: &App, h: &mut Exchange<'_>) -> Result<(), AppError> {
        let picture = TopologyState::of(app).state(true)?;
        let less = h.reads_less();
        let version = BoardVersion::told(&Coerce::text(picture.get("stateVersion")), less);
        let tag = BoardVersion::tag(&version);
        if BoardVersion::asked(h.field("If-None-Match").as_deref(), &tag) {
            h.not_modified(&tag);
            return Ok(());
        }
        // `?since=<version>`: what changed since the picture the page holds (stage 4) — or, for a version this run does not keep, the
        // whole picture.
        let since = h.parsed.param("since");
        let changes = since.as_deref().and_then(|told| {
            let mut changes = app.board_version.changes(&picture, BoardVersion::held(told, less)?)?;
            Coerce::put(&mut changes, "changesSince", json!(told));
            Some(changes)
        });
        let mut answer = changes.unwrap_or(picture);
        Coerce::put(&mut answer, "stateVersion", json!(version));
        h.ok_compact_tagged(&answer, &tag);
        Ok(())
    }

    fn assignments(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let result = Assignments::of(app).apply(&body)?;
        Asked::send_with_fresh_board(app, h, json!({"ok": true, "result": result}))
    }

    fn bind(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let result = Assignments::of(app).bind(&body)?;
        Asked::send_with_fresh_board(app, h, json!({"ok": true, "result": result}))
    }

    fn client_alias(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let result = ClientDesk::of(app).set_alias(body.get("hostId"), body.get("name"))?;
        Asked::send_with_board(app, h, json!({"ok": true, "result": result}))
    }

    fn server_order(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let done = ServerOrder::save(app, body.get("order"))?;
        Asked::send_with_board(app, h, done)
    }

    fn client_order(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        let done = ClientOrder::save(app, body.get("order"))?;
        Asked::send_with_board(app, h, done)
    }

    fn route_context(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&Assignments::of(app).set_context(&body)?);
        Ok(())
    }

    fn route_remove(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&Assignments::of(app).remove_route(&body)?);
        Ok(())
    }

    fn route_model(app: &App, h: &mut Exchange<'_>, body: Value) -> Result<(), AppError> {
        h.ok(&Assignments::of(app).set_model(&body)?);
        Ok(())
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::host_power::HostPower;
    use crate::store::topology::Topology;
    use crate::tests::{HandClock, OneAnswer, TestApp, TestFolder, put_down};
    use std::collections::BTreeMap;

    /// The answer of the route table's own GET of `/api/topology`, as the server calls it.
    fn read(app: &App) -> (u16, String) {
        let (_, handler) = TopologyRoutes::ROUTES.get.iter().find(|(path, _)| *path == "/api/topology").unwrap();
        let (status, _, body) = OneAnswer::of("/api/topology", &[], |h| handler(app, h).unwrap());
        (status, String::from_utf8(body).unwrap())
    }

    #[test]
    fn the_board_s_read_is_json_without_indentation() {
        let folder = TestFolder::new("topology-read");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let (status, body) = read(&app);
        let picture: Value = serde_json::from_str(&body).unwrap();
        assert_eq!((status, picture.get("nodes").is_some()), (200, true), "the board's picture");
        assert!(
            !body.contains("\n "),
            "issue #85: no indentation — it made 1.64 MB of the live 0.73 MB, built, zipped and parsed every read"
        );
        assert_eq!(
            body,
            rules::PythonJson::compact_letters(&picture),
            "negative: not a word of indentation anywhere, the letters as themselves"
        );
        let (_, _, written) =
            OneAnswer::of("/api/topology/client-alias", &[], |h| Asked::send_with_board(&app, h, json!({"ok": true})).unwrap());
        let written = String::from_utf8(written).unwrap();
        let answer: Value = serde_json::from_str(&written).unwrap();
        assert_eq!(
            (written == rules::PythonJson::compact_letters(&answer), answer["topology"].get("nodes").is_some()),
            (true, true),
            "a write's answer carries the board without indentation as well"
        );
    }

    #[test]
    fn each_cell_is_on_the_board_once_on_its_machine() {
        let folder = TestFolder::new("topology-cells-once");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        let report = json!({"host": {"id": "box", "name": "Box", "ip": "10.0.0.5"},
                            "llamaNodes": [{"id": "c1", "running": true, "phase": "running"}]});
        crate::fleet::reports::FleetReads::of(&app).record(&report, false).unwrap();
        let picture: Value = serde_json::from_str(&read(&app).1).unwrap();
        let on_machine: Vec<Value> =
            picture["nodes"][0]["servers"].as_array().unwrap().iter().map(|row| row["cellId"].clone()).collect();
        assert_eq!(on_machine, [json!("c1")], "the cell stands on its machine");
        assert!(
            picture["server"].get("llamaServers").is_none(),
            "negative (issue #85): no second copy of every cell under the controller"
        );
        assert_eq!(picture["server"]["id"], json!("controller"), "the controller's machine itself stays");
    }

    /// The status, the entity tag and the body of a read naming `tag` in `If-None-Match` ("" for none).
    fn read_with(app: &App, tag: &str) -> (u16, String, String) {
        let (_, handler) = TopologyRoutes::ROUTES.get.iter().find(|(path, _)| *path == "/api/topology").unwrap();
        let fields: Vec<(&str, &str)> = if tag.is_empty() { Vec::new() } else { vec![("If-None-Match", tag)] };
        let (status, head, body) = OneAnswer::of("/api/topology", &fields, |h| handler(app, h).unwrap());
        let etag = head.lines().find_map(|line| line.strip_prefix("ETag: ")).unwrap_or("").to_string();
        (status, etag, String::from_utf8(body).unwrap())
    }

    fn box_report(used_mib: i64, uptime: i64) -> Value {
        json!({"host": {"id": "box", "name": "Box", "ip": "10.0.0.5"},
               "gpus": [{"index": 0, "name": "RTX", "memoryUsedMiB": used_mib}],
               "llamaNodes": [{"id": "c1", "running": true, "phase": "running", "pid": 4242, "uptimeSec": uptime}]})
    }

    #[test]
    fn an_unchanged_picture_is_answered_304_while_time_passes() {
        let folder = TestFolder::new("topology-etag");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        crate::fleet::reports::FleetReads::of(&app).record(&box_report(2048, 100), false).unwrap();
        assert!(
            app.cells_follow.idle(std::time::Duration::from_secs(10)),
            "the report's own work (the routers' outputs following its cells) ends"
        );
        let (status, tag, body) = read_with(&app, "");
        let picture: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            (status, tag.clone()),
            (200, BoardVersion::tag(&Coerce::text(picture.get("stateVersion")))),
            "the picture with its version as its tag"
        );
        clock.pass(30);
        assert_eq!(
            read_with(&app, &tag),
            (304, tag.clone(), String::new()),
            "issue #85: nothing changed — 304, no body, though 30 s passed"
        );
        crate::fleet::reports::FleetReads::of(&app).record(&box_report(4096, 130), false).unwrap();
        let (status, moved, body) = read_with(&app, &tag);
        assert_eq!(
            (status, moved != tag, !body.is_empty()),
            (200, true, true),
            "negative: a report that says something new is a new picture"
        );
        assert_eq!(read_with(&app, "W/\"old-1\"").0, 200, "negative: a version that is not the current one gets the picture");
    }

    #[test]
    fn the_picture_says_times_not_ages() {
        let folder = TestFolder::new("topology-times");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        crate::fleet::reports::FleetReads::of(&app).record(&box_report(2048, 100), false).unwrap();
        clock.pass(7);
        let picture: Value = serde_json::from_str(&read_with(&app, "").2).unwrap();
        let node = &picture["nodes"][0];
        assert_eq!(
            (node["lastSeen"].clone(), node.get("ageSeconds").is_none()),
            (json!(1000), true),
            "the report's moment, not its age"
        );
        assert!(picture["hosts"][0].get("ageSeconds").is_none(), "negative: no age on the hosts either");
        let cell = &node["servers"][0];
        assert_eq!(
            (cell["startedAt"].clone(), cell.get("uptimeSec").is_none()),
            (json!(900), true),
            "the run's start: the report's moment less its uptime"
        );
        let reported = &picture["hosts"][0]["llamaNodes"][0];
        assert_eq!(
            (reported["startedAt"].clone(), reported.get("uptimeSec").is_none()),
            (json!(900), true),
            "negative: the report the board carries keeps the start too, not the uptime that moved with every report"
        );
    }

    #[test]
    fn the_picture_says_no_hours_of_a_model_or_a_cell_and_those_of_the_machine_s_power_as_before() {
        let folder = TestFolder::new("topology-no-schedules");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1000));
        crate::fleet::reports::FleetReads::of(&app).record(&box_report(2048, 100), false).unwrap();
        // What a release before #766 left in its two files: a cell that runs, one that stands, and a model, each with its hours.
        let slot =
            json!({"hostId": "box", "config": {}, "schedule": {"enabled": true, "start": "22:00", "stop": "08:00", "days": []}});
        app.admin.saving(|doc| ["c1", "c2"].map(|id| Topology::of(doc).put_slot(id, slot.clone())));
        let shut = json!({"acc:key/two": {"enabled": true, "windows": [{"days": [], "from": "09:00", "to": "18:00"}]}});
        put_down(&app.paths.cloud_providers_file, &json!({"accounts": [], "pools": [], "schedules": shut}));
        HostPower::of(&app).set_schedule(&json!({"hostId": "box", "schedule": {"enabled": true, "at": "03:00"}})).unwrap();
        let picture: Value = serde_json::from_str(&read_with(&app, "").2).unwrap();
        assert_eq!(picture.get("modelSchedules"), None);
        let node = &picture["nodes"][0];
        let cells = node["servers"].as_array().unwrap();
        let hours: Vec<(&Value, Option<&Value>)> = cells.iter().map(|cell| (&cell["cellId"], cell.get("schedule"))).collect();
        assert_eq!(hours, [(&json!("c1"), None), (&json!("c2"), None)]);
        assert_eq!(node["powerSchedule"]["at"], json!("03:00"), "negative: the hour the machine goes off at is said as before");
    }

    #[test]
    fn a_run_s_start_holds_through_a_second_of_wobble_and_moves_with_a_new_run() {
        let folder = TestFolder::new("topology-start");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let reads = crate::fleet::reports::FleetReads::of(&app);
        let started = |app: &App| {
            let picture: Value = serde_json::from_str(&read_with(app, "").2).unwrap();
            picture["nodes"][0]["servers"][0]["startedAt"].clone()
        };
        reads.record(&box_report(2048, 100), false).unwrap();
        clock.pass(10);
        reads.record(&box_report(2048, 109), false).unwrap();
        assert_eq!(started(&app), json!(900), "the next report puts it a second later: the same run, the same start");
        clock.pass(10);
        let mut again = box_report(2048, 119);
        again["llamaNodes"][0]["pid"] = json!(5151);
        reads.record(&again, false).unwrap();
        assert_eq!(
            started(&app),
            json!(901),
            "negative: another process is another run, its own start, though it falls a second from the old one"
        );
    }

    /// Every file under `folder` with its bytes: what a read must leave as it found it.
    fn files(folder: &std::path::Path) -> BTreeMap<String, Vec<u8>> {
        let mut out = BTreeMap::new();
        let mut left = vec![folder.to_path_buf()];
        while let Some(place) = left.pop() {
            for entry in std::fs::read_dir(&place).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    left.push(path);
                } else {
                    out.insert(path.display().to_string(), std::fs::read(&path).unwrap());
                }
            }
        }
        out
    }

    fn other_report() -> Value {
        json!({"host": {"id": "other", "name": "Other", "ip": "10.0.0.6"},
               "llamaNodes": [{"id": "c9", "running": true, "phase": "running", "pid": 9, "uptimeSec": 50}]})
    }

    #[test]
    fn a_page_that_holds_a_version_is_told_what_changed_since() {
        let folder = TestFolder::new("topology-since");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let reads = crate::fleet::reports::FleetReads::of(&app);
        reads.record(&box_report(2048, 100), false).unwrap();
        reads.record(&other_report(), false).unwrap();
        assert!(app.cells_follow.idle(std::time::Duration::from_secs(10)), "the reports' own work ends");
        let held: Value = serde_json::from_str(&read_with(&app, "").2).unwrap();
        let since = Coerce::text(held.get("stateVersion"));
        let ask = |since: &str| {
            let (_, handler) = TopologyRoutes::ROUTES.get.iter().find(|(path, _)| *path == "/api/topology").unwrap();
            let target = format!("/api/topology?since={since}");
            let (status, _, body) = OneAnswer::of(&target, &[], |h| handler(&app, h).unwrap());
            (
                status,
                if body.is_empty() {
                    Value::Null
                } else {
                    serde_json::from_str::<Value>(&String::from_utf8(body).unwrap()).unwrap()
                },
            )
        };
        clock.pass(5);
        reads.record(&box_report(4096, 105), false).unwrap();
        assert!(app.cells_follow.idle(std::time::Duration::from_secs(10)), "the report's own work ends");
        let (status, changes) = ask(&since);
        let ids = |rows: &Value| rows.as_array().unwrap().iter().map(|row| row["id"].clone()).collect::<Vec<_>>();
        assert_eq!(
            (status, changes["changesSince"].clone()),
            (200, json!(since)),
            "issue #85, stage 4: what changed since the version held"
        );
        assert_eq!(
            (ids(&changes["nodes"]), ids(&changes["hosts"])),
            (vec![json!("box")], vec![json!("box")]),
            "only the machine that reported, and its report"
        );
        assert!(changes["nodes"][0].get("servers").is_none(), "a machine comes without its cells: they are items of their own");
        assert_eq!(
            changes["order"]["nodes"],
            json!(["box", "other"]),
            "the order of what there is: what went is what it no longer names"
        );
        assert_eq!(changes["order"]["cells"], json!({"box": ["c1"], "other": ["c9"]}), "each machine's cells in their order");
        assert_eq!(
            (changes["stateVersion"] == held["stateVersion"], changes.get("proxies").is_none()),
            (false, true),
            "negative: a new version, and not the whole picture"
        );
        let (status, whole) = ask("nope-3");
        assert_eq!(
            (status, whole.get("changesSince").is_none(), whole["nodes"][0].get("servers").is_some()),
            (200, true, true),
            "negative: a version this run never said — the whole picture"
        );
        let current = Coerce::text(changes.get("stateVersion"));
        assert_eq!(ask(&current).0, 200, "since the current version: nothing changed — an empty set of changes");
        assert_eq!(ask(&current).1["nodes"], json!([]), "no machine moved");
    }

    /// The ids of the board's router's outputs, as the file holds them.
    fn outputs_on_disk(app: &App) -> Vec<String> {
        let payload = crate::proxies::config::ProxiesConfig::of(app).read_payload();
        payload["routers"][0]["outputs"].as_array().into_iter().flatten().map(|row| Coerce::text(row.get("id"))).collect()
    }

    /// An output nothing on the board stands behind, written into the file as a save of the routers from an older page leaves one.
    fn stale_output(app: &App) {
        let config = crate::proxies::config::ProxiesConfig::of(app);
        let gone = crate::proxies::config::ProxiesConfig::pool_output(&json!({"id": "gone", "name": "Gone"}));
        config
            .change(|payload| {
                payload["routers"][0]["outputs"].as_array_mut().unwrap().push(gone);
                Ok(())
            })
            .unwrap();
    }

    /// A machine that reported and a pool — the router's one output, `cb:<pool>` —, the report's own work done, and an output nothing
    /// stands behind left in the file: what the board's router should say differs from what the file says. The pool's output.
    fn outputs_out_of_line(app: &App) -> String {
        let pool = crate::cloud::pools::PoolDesk::of(app).create(Some(&json!("One")), None, None, None, None).unwrap();
        crate::fleet::reports::FleetReads::of(app).record(&box_report(2048, 100), false).unwrap();
        // The report kicks the routers' outputs to follow its cells, on a thread of its own: what it writes is the report's, not a read's.
        assert!(app.cells_follow.idle(std::time::Duration::from_secs(10)), "the report's own work ends");
        let output = format!("cb:{}", Coerce::text(pool.get("id")));
        assert_eq!(outputs_on_disk(app), [output.as_str()], "the report's own work brought the outputs in line");
        stale_output(app);
        app.admin.save().unwrap();
        output
    }

    #[test]
    fn reads_of_the_board_write_nothing() {
        let folder = TestFolder::new("topology-reads-write-nothing");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let output = outputs_out_of_line(&app);
        let before = files(&folder.path);
        let mut shown: Vec<String> = Vec::new();
        for _ in 0..5 {
            clock.pass(2);
            assert_eq!(read_with(&app, "").0, 200);
            let picture = crate::topology::TopologyState::of(&app).state(true).unwrap();
            shown = picture["routers"][0]["outputs"].as_array().unwrap().iter().map(|row| Coerce::text(row.get("id"))).collect();
        }
        assert_eq!(
            shown,
            [output.as_str()],
            "the board shows the outputs as they follow it: the one nothing stands behind is not shown"
        );
        assert_eq!(
            files(&folder.path).keys().collect::<Vec<_>>(),
            before.keys().collect::<Vec<_>>(),
            "issue #85: five reads make no file"
        );
        assert!(files(&folder.path) == before, "five reads write no byte");
        assert!(
            !app.admin.save_if_touched() && files(&folder.path) == before,
            "the admin document's writer, passing after them, finds nothing to write: a read changed nothing that outlives a restart"
        );
        assert_eq!(
            outputs_on_disk(&app),
            [output, "cb:gone".to_string()],
            "negative: the output nothing stands behind stays — a read no longer rewrites the routers' outputs and saves them"
        );
        assert!(app.board_watch.watched(app.now()), "a read only says a board is watched: its tick keeps the picture fresh");
    }

    #[test]
    fn the_routers_outputs_follow_a_write_and_the_tick_whether_a_board_is_open_or_not() {
        let folder = TestFolder::new("topology-outputs-follow");
        let clock = HandClock::at(1000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let output = outputs_out_of_line(&app);
        assert!(!app.board_watch.watched(app.now()), "nobody looks at the board");
        crate::topology::watch::BoardWatch::pass(&app);
        assert_eq!(outputs_on_disk(&app), [output.as_str()], "the tick brings the outputs in line, for the file changed");
        assert_eq!(read_with(&app, "").0, 200);
        let before = files(&folder.path);
        crate::topology::watch::BoardWatch::pass(&app);
        assert!(files(&folder.path) == before, "negative: outputs in line, a pass of the tick writes nothing");
        stale_output(&app);
        let (_, _, body) =
            OneAnswer::of("/api/pools/order", &[], |h| Asked::send_with_board(&app, h, json!({"ok": true})).unwrap());
        let answer: Value = serde_json::from_slice(&body).unwrap();
        let shown: Vec<String> = answer["topology"]["routers"][0]["outputs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| Coerce::text(row.get("id")))
            .collect();
        assert_eq!(
            (outputs_on_disk(&app), shown),
            (vec![output.clone()], vec![output]),
            "a write brings the outputs in line before it shows the board, and its answer shows them so"
        );
    }
}
