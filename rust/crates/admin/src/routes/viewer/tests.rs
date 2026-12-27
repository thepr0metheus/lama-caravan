//! What an account that may only read gets to read: through the server and past its door, signed in with a password as a person is.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

#[path = "tests/fields/tests.rs"]
mod fields;
#[path = "tests/lines/tests.rs"]
mod lines;
#[path = "tests/planted/tests.rs"]
mod planted;
#[path = "tests/sent_back/tests.rs"]
mod sent_back;

use crate::app::App;
use crate::config::shown::viewer::ViewerSight;
use crate::routes::AllRoutes;
use crate::store::base::Document;
use crate::store::topology::Topology;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
use crate::web::{RouteTable, server::ServedOnce};
use planted::Planted;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A controller with one administrator and one viewer.
struct Door {
    folder: TestFolder,
    app: Arc<App>,
    routes: RouteTable,
}

impl Door {
    const PASSWORD: &str = "a test password";
    /// The moment its clock stands at: what an answer says of the time is the same however long a test takes.
    const NOW: u64 = 1_766_700_000;

    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        // Said here, the version of Codex is asked of nobody: a test has no internet, and each failure to reach it is counted in the board's picture.
        let said = [("CARAVAN_CODEX_CLIENT_VERSION", "0.160.0")];
        let app = TestApp::with_clock(&folder.path, &said, HandClock::at(Self::NOW));
        for role in ["admin", "viewer"] {
            app.auth.create_user(role, Self::PASSWORD, role, 1_000).unwrap();
        }
        Self { folder, app, routes: AllRoutes::table().unwrap() }
    }

    /// The head and the body of the answer to `method target`, asked with `cookie`.
    fn ask(&self, cookie: &str, method: &str, target: &str, body: &str) -> (String, String) {
        self.ask_holding("", cookie, method, target, body)
    }

    /// The same by one who holds the answer of version `held` already: "" for nobody.
    fn ask_holding(&self, held: &str, cookie: &str, method: &str, target: &str, body: &str) -> (String, String) {
        let held = if held.is_empty() { String::new() } else { format!("If-None-Match: W/\"{held}\"\r\n") };
        self.ask_saying(&held, cookie, method, target, body)
    }

    /// Machine `box` reports its cells `nodes`, as a machine does: by the fleet's `token`.
    fn hears(&self, token: &str, nodes: &[Value]) {
        let report = json!({"host": {"id": "box", "name": "Box", "ip": "127.0.0.1"}, "gpus": [], "llamaNodes": nodes, "llamaNode": nodes.first()});
        let token = format!("X-Caravan-Token: {token}\r\n");
        let (head, body) = self.ask_saying(&token, "", "POST", "/api/topology/client-heartbeat", &report.to_string());
        assert_eq!(Self::status(&head), 200, "the report is taken: {body}");
    }

    /// The same with the lines `more` in the head of the request.
    fn ask_saying(&self, more: &str, cookie: &str, method: &str, target: &str, body: &str) -> (String, String) {
        let request = format!(
            "{method} {target} HTTP/1.1\r\nHost: board\r\n{more}Cookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let answer = ServedOnce::answer(&self.app, &self.routes, &request).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        (head.to_string(), body.to_string())
    }

    fn status(head: &str) -> u16 {
        head.split_ascii_whitespace().nth(1).unwrap().parse().unwrap()
    }

    /// The cookie of a sign-in as `role`, taken where the sign-in page takes it.
    fn sign_in(&self, role: &str) -> String {
        let (head, body) =
            self.ask("", "POST", "/api/auth/login", &json!({"username": role, "password": Self::PASSWORD}).to_string());
        assert_eq!(Self::status(&head), 200, "{role} signs in: {body}");
        let set = head.lines().find_map(|line| line.strip_prefix("Set-Cookie: ")).unwrap();
        set.split(';').next().unwrap().to_string()
    }

    /// The places where two answers differ, each by its path, and what stood there in the one and in the other.
    fn moved(path: &str, was: &Value, is: &Value) -> Vec<(String, String)> {
        match (was, is) {
            (Value::Object(was), Value::Object(is)) => {
                let names: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
                let said = |row: &serde_json::Map<String, Value>, name: &str| row.get(name).cloned().unwrap_or(Value::Null);
                names
                    .into_iter()
                    .flat_map(|name| Self::moved(&format!("{path}.{name}"), &said(was, name), &said(is, name)))
                    .collect()
            }
            (Value::Array(was), Value::Array(is)) if was.len() == is.len() => {
                was.iter().zip(is).flat_map(|(was, is)| Self::moved(path, was, is)).collect()
            }
            _ if was == is => Vec::new(),
            _ => vec![(path.trim_start_matches('.').to_string(), format!("{was} → {is}"))],
        }
    }

    fn get(&self, cookie: &str, target: &str) -> (u16, Value) {
        let (head, body) = self.ask(cookie, "GET", target, "");
        (Self::status(&head), serde_json::from_str(&body).unwrap())
    }

    /// Each of `targets` is an administrator's: it answers one, and neither the viewer nor somebody who signed in with nothing.
    fn answers_an_administrator_alone(&self, targets: &[&str]) {
        let (admin, viewer) = (self.sign_in("admin"), self.sign_in("viewer"));
        assert_eq!(self.get(&viewer, "/api/settings/backups").0, 200, "the viewer is signed in, and reads what a viewer may");
        for target in targets {
            let path = target.split('?').next().unwrap();
            let refusal = json!({"error": "read-only account", "key": "onlyAdminSees", "params": {"path": path}});
            assert_eq!(self.get(&viewer, target), (403, refusal), "{target}: the page says who sees it by the key");
            assert_eq!(self.get("", target), (401, json!({"error": "authentication required"})), "{target}: nobody signed in");
            let (status, said) = self.get(&admin, target);
            assert_eq!(status, 200, "{target}: an administrator is answered: {said}");
        }
    }
}

/// The settings file is an administrator's, with the keys in it and without: one rule for the address, whatever it is asked for.
#[test]
fn the_settings_file_is_an_administrator_s() {
    let targets = ["/api/settings/export?secrets=1", "/api/settings/export?secrets=0", "/api/settings/export"];
    Door::new("viewer-settings-file").answers_an_administrator_alone(&targets);
}

/// The text of a script stands in the form that changes a build, and a viewer changes none.
#[test]
fn the_text_of_a_script_is_an_administrator_s() {
    let door = Door::new("viewer-script-text");
    std::fs::write(door.folder.path.join("home/start.sh"), "echo a test script\n").unwrap();
    door.answers_an_administrator_alone(&["/api/script-preview?path=start.sh"]);
}

/// No answer gives a viewer a secret: each made-up one lies where a real one may, and every address the program answers a `GET` at is asked.
#[test]
fn no_answer_gives_a_viewer_a_secret() {
    let planted = Planted::new("viewer-secrets");
    let seen = planted.seen_by(&planted.door.sign_in("viewer"));
    assert_eq!(seen, BTreeMap::new());
}

/// An administrator reads each of them where it stands: hidden is what is told to a viewer, not what is kept.
#[test]
fn an_administrator_reads_every_secret_where_it_stands() {
    let planted = Planted::new("administrator-secrets");
    let seen = planted.seen_by(&planted.door.sign_in("admin"));
    let bare: BTreeMap<&str, String> = seen
        .iter()
        .filter(|(target, _)| !target.contains('?'))
        .map(|(target, found)| {
            (target.as_str(), found.iter().map(|one| one.trim_start_matches(Planted::MARK)).collect::<Vec<_>>().join(" "))
        })
        .collect();
    let told = [
        ("/api/agent-proxies/raw", "client-key"),
        (
            "/api/agent-proxy-logs",
            "asked-header asked-parameter blocked-in-its-turn cloud-header preview-beside preview-of-a-row preview-queued provider-answered \
             provider-code provider-echo provider-retried provider-said refused-in-its-turn refused-request",
        ),
        ("/api/aliases", "alias-comment command-word launch-health launch-line noted-value offered-word"),
        ("/api/cloud-upstream-errors", "provider-code provider-echo"),
        ("/api/engine-catalog", "engine-note link-name"),
        ("/api/engine-ids", "launch-health launch-line offered-word"),
        ("/api/engine-moves", "group-failure"),
        ("/api/engines/installed", "install-words source-password"),
        ("/api/launch-sets", "set-value"),
        ("/api/model-notes", "engine-note model-comment model-note model-params"),
        (
            "/api/nominations",
            "category folder judge judge-model kept-answer nickname purpose question reference rule seat seat-model title",
        ),
        ("/api/nominations/places", "category"),
        ("/api/on-demand/groups", "group-failure group-history"),
        (
            "/api/settings/export",
            "alias-comment alias-value base-parameter base-password base-path cell-note client-id command command-flag command-word crash-reason \
             crash-tail engine-note env env-tail extra field-key field-of-tomorrow health-path history history-env install-words last-error \
             last-error-alone launch-health launch-line line-alone line-of-a-stranger line-that-fell link-name model-comment model-note model-params \
             noted-value odd-password odd-state odd-tail offered-word outside-download outside-model outside-server role-value run-path script-extra script-key set-value \
             source-password token-password",
        ),
        ("/api/state", "script-extra script-key"),
        (
            "/api/system-monitor",
            "preview-last preview-live preview-recent provider-code provider-echo provider-health refused-request",
        ),
        (
            "/api/topology",
            "alias-value base-parameter base-password base-path cell-note client-id command command-flag crash-reason crash-tail env env-tail extra \
             field-key field-of-tomorrow health-path history history-env install-words last-error last-error-alone line-alone line-of-a-stranger \
             line-that-fell model-note odd-password odd-state odd-tail outside-download outside-model outside-server role-value run-path source-password \
             starting-tail token-password",
        ),
    ];
    assert_eq!(bare, told.into_iter().map(|(path, words)| (path, words.to_string())).collect());
}

/// A viewer reads less only where a key may stand: every other field of these answers is as an administrator has it, for the pages draw by them.
#[test]
fn a_viewer_loses_what_may_hold_a_key_and_nothing_beside_it() {
    let planted = Planted::new("viewer-loses");
    let door = &planted.door;
    let (admin, viewer) = (door.sign_in("admin"), door.sign_in("viewer"));
    let mut lost: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for target in planted.addresses() {
        let path = target.split('?').next().unwrap();
        if ViewerSight::of(path, &Document::new()).is_some() {
            let mut before = door.get(&admin, &target).1;
            // The first read starts the sources. Compare the same finished reading for the two accounts.
            if path == "/api/nominations" {
                let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
                while before["sources"].as_object().unwrap().values().any(|row| row["loading"] == true) {
                    assert!(std::time::Instant::now() < until, "the nomination sources did not settle");
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    before = door.get(&admin, &target).1;
                }
            }
            let places = Door::moved("", &before, &door.get(&viewer, &target).1);
            lost.entry(path.to_string()).or_default().extend(places.into_iter().map(|(place, _)| place));
        }
    }
    for (path, asked) in planted.questions() {
        let said = |cookie: &str| serde_json::from_str(&door.ask(cookie, "POST", &path, &asked).1).unwrap();
        let places = Door::moved("", &said(&admin), &said(&viewer));
        lost.entry(path).or_default().extend(places.into_iter().map(|(place, _)| place));
    }
    // What the computer the test runs on does now moves by itself.
    let own = |place: &String| ["cpu.", "gpu.", "memory."].iter().any(|part| place.starts_with(part));
    lost.get_mut("/api/state").unwrap().retain(|place| !own(place));
    let told: [(&str, &[&str]); 23] = [
        (
            "/api/agent-proxy-logs",
            &[
                "rows.active.request.lastTextPreview",
                "rows.cloudHeaders",
                "rows.error",
                "rows.errorKind",
                "rows.item.error",
                "rows.item.errorKind",
                "rows.item.headers.authorization",
                "rows.item.path",
                "rows.item.request.lastTextPreview",
                "rows.path",
                "rows.queue.request.lastTextPreview",
                "rows.upstreamErrorBody",
                "rows.upstream_response.body",
            ],
        ),
        (
            "/api/aliases",
            &[
                "aliases.commands.E1.words",
                "aliases.comment",
                "aliases.valueNotes.note",
                "aliases.valueNotes.value",
                "engineIds.commandOffers.command.words",
                "engineIds.launch.command",
                "engineIds.launch.health",
            ],
        ),
        ("/api/cell-places", &[]),
        ("/api/cloud-accounts/cabinet-credits", &[]),
        ("/api/cloud-accounts/qwen-night", &[]),
        ("/api/cloud-upstream-errors", &["byAccount.openrouter-main.error", "byAccount.openrouter-main.kind"]),
        ("/api/engine-catalog", &["engines.added.link.url", "engines.note"]),
        ("/api/engine-ids", &["engineIds.commandOffers.command.words", "engineIds.launch.command", "engineIds.launch.health"]),
        ("/api/engine-moves", &["engines.last.builds.why.error"]),
        ("/api/engines/installed", &["machines.installed.error", "machines.installed.source.git.url"]),
        ("/api/fleet/llama-update-status", &[]),
        ("/api/fleet/vllm/update-status", &[]),
        ("/api/gpu-driver", &[]),
        ("/api/gpu-driver/update-status", &[]),
        ("/api/launch-sets", &["sets.values.u-key"]),
        ("/api/machine-runs", &["runs.name"]),
        (
            "/api/nominations",
            &[
                "answers",
                "nominations.code.meaning",
                "nominations.n0.name",
                "tasks.t1-1.title",
                "tasks.t1-1.text",
                "tasks.t1-1.answer",
                "tasks.t1-2.rule",
                "tasks.t1-3.rule",
                "participants.test-run.name",
                "participants.test-run.file",
                "results.test-run.t1-2.said.agent",
                "results.test-run.t1-2.said.model",
                // How each kind of round would go, and who the judges are, is the owner's.
                "judging.of.logic.round.judges",
                "judging.of.logic.round.of",
                "judging.of.logic.round.until",
                "judging.closed",
            ],
        ),
        ("/api/nominations/places", &["nominations.name"]),
        ("/api/model-notes", &["comments.maker", "notes.maker", "params.maker", "runners.note"]),
        ("/api/on-demand/groups", &["groups.cells.run.error", "groups.cells.waits.error", "groups.switch.history.error"]),
        ("/api/state", &["config.API_KEY", "config.EXTRA_ARGS"]),
        (
            "/api/system-monitor",
            &[
                "incidents.error",
                "incidents.summary",
                "latest.agentProxies.agents.client-a.active.request.lastTextPreview",
                "latest.agentProxies.agents.client-a.last.request.lastTextPreview",
                "latest.agentProxies.agents.client-a.recent.error",
                "latest.agentProxies.agents.client-a.recent.errorKind",
                "latest.agentProxies.agents.client-a.recent.request.lastTextPreview",
                "latest.agentProxies.outputHealth.cb:p.message",
                "latest.correlatedActivity.activeRequests.request.lastTextPreview",
                "latest.correlatedActivity.byProxy.Client A.active.request.lastTextPreview",
                "latest.correlatedActivity.byProxy.Client A.last.request.lastTextPreview",
                "latest.correlatedActivity.byProxy.Client A.recent.error",
                "latest.correlatedActivity.byProxy.Client A.recent.request.lastTextPreview",
                "latest.correlatedActivity.recentRequests.error",
                "latest.correlatedActivity.recentRequests.request.lastTextPreview",
                "samples.correlatedActivity.recentRequests.error",
            ],
        ),
        (
            "/api/topology",
            &[
                "cellModelNotes.c0a1b2c01",
                "cellModelNotes.c0a1b2c03",
                "cellModelNotes.c0a1b2c04",
                "cellNotes.c0a1b2c02",
                "cloudAccounts.baseUrl",
                "cloudAccounts.oauthConfig.clientId",
                "cloudAccounts.oauthConfig.tokenUrl",
                "cloudApiHealth.endpoints.odd-address:costs.lastError",
                "hosts.engines.downloadError.error",
                "hosts.engines.models.actionError.error",
                "hosts.engines.serverError.error",
                "hosts.installedEngines.error",
                "hosts.installedEngines.source.git.url",
                "hosts.llamaNode.lastError",
                "hosts.llamaNode.modelPath",
                "hosts.llamaNodes.crash.reason",
                "hosts.llamaNodes.crash.tail",
                "hosts.llamaNodes.healthPath",
                "hosts.llamaNodes.lastError",
                "hosts.llamaNodes.modelPath",
                "hosts.llamaNodes.startingTail",
                "nodes.engines.downloadError.error",
                "nodes.engines.models.actionError.error",
                "nodes.engines.serverError.error",
                "nodes.servers.cellLabel",
                "nodes.servers.cellMeta.targetLang",
                "nodes.servers.commandHistory.command",
                "nodes.servers.commandHistory.env",
                "nodes.servers.commandHistory.shown",
                "nodes.servers.crash.reason",
                "nodes.servers.crash.tail",
                "nodes.servers.lastError",
                "nodes.servers.model",
                "nodes.servers.modelPath",
                "nodes.servers.savedCommand",
                "nodes.servers.slotConfig.API_KEY",
                "nodes.servers.slotConfig.COMMAND",
                "nodes.servers.slotConfig.ENV",
                "nodes.servers.slotConfig.EXTRA_ARGS",
                "nodes.servers.slotConfig.FIELD_OF_TOMORROW",
                "nodes.servers.slotConfig.HEALTH_PATH",
                "nodes.servers.slotConfig.roleWords.target-language",
                "nodes.servers.slotValues.u-key",
                "nodes.servers.slotValues.u-tongue",
                "stateVersion",
            ],
        ),
    ];
    let told = told.map(|(path, places)| (path.to_string(), places.iter().map(ToString::to_string).collect()));
    assert_eq!(lost, BTreeMap::from(told));
}

/// Where a kept build can stand is read by a viewer as an administrator reads it (#753). Settings of a viewer's own are not: they are weighed for whoever
/// may change a build.
#[test]
fn a_viewer_asks_where_a_kept_build_can_stand_and_nothing_of_its_own() {
    let planted = Planted::new("viewer-places");
    let door = &planted.door;
    let (admin, viewer) = (door.sign_in("admin"), door.sign_in("viewer"));
    let ask = |cookie: &str, body: &Value| {
        let (head, said) = door.ask(cookie, "POST", "/api/cell-places", &body.to_string());
        (Door::status(&head), serde_json::from_str::<Value>(&said).unwrap())
    };
    let kept = json!({"hostId": "box", "cellId": Planted::FIELDS});
    let (status, said) = ask(&viewer, &kept);
    assert_eq!((status, said["places"].as_array().unwrap().len()), (200, 2), "its one card and the memory: {said}");
    let mut made_up = kept;
    made_up["config"] = json!({"MODEL_FILE": "maker/z.gguf", "DEVICE": "CPU"});
    assert_eq!(ask(&viewer, &made_up), (200, said.clone()), "what it sends of its own is not read");
    assert_ne!(ask(&admin, &made_up).1, said, "negative: an administrator's is");
    let draft = json!({"hostId": "box", "config": made_up["config"]});
    assert_eq!(ask(&viewer, &draft), (403, json!({"error": "read-only account", "key": "accountOnlyReads", "params": {}})));
    assert_eq!(ask(&admin, &draft).0, 200);
    assert_eq!(ask("", &draft), (401, json!({"error": "authentication required"})), "nobody signed in");
}

/// The board's picture as a viewer holds it is another one: its version, its «nothing changed» and what changed since are its own.
#[test]
fn a_viewer_s_picture_of_the_board_has_a_version_of_its_own() {
    let planted = Planted::new("viewer-board-version");
    let door = &planted.door;
    let (admin, viewer) = (door.sign_in("admin"), door.sign_in("viewer"));
    let version = |cookie: &str| door.get(cookie, "/api/topology").1["stateVersion"].as_str().unwrap().to_string();
    let picture = || door.get(&admin, "/api/topology").1;
    assert_eq!(
        Door::moved("", &picture(), &picture()),
        Vec::new(),
        "the condition: the picture stands still between two questions"
    );
    let (whole, less) = (version(&admin), version(&viewer));
    let asked = |cookie: &str, held: &str| Door::status(&door.ask_holding(held, cookie, "GET", "/api/topology", "").0);
    assert_eq!((asked(&admin, &whole), asked(&viewer, &less)), (304, 304), "nothing changed for either");
    assert_eq!(
        (asked(&admin, &less), asked(&viewer, &whole)),
        (200, 200),
        "negative: the picture of the other account is another one"
    );
    door.app.admin.saving(|doc| {
        Coerce::put(&mut Topology::of(doc).slots()[Planted::FIELDS]["config"], "CTX_SIZE", json!("8192"));
    });
    for (cookie, held) in [(&admin, &whole), (&viewer, &less)] {
        let (_, changes) = door.get(cookie, &format!("/api/topology?since={held}"));
        assert_eq!(changes["changesSince"], json!(held), "what changed is told since the version the page named");
        let rows = changes["cells"]["box"].as_array().unwrap();
        assert_eq!((rows.len(), &rows[0]["slotConfig"]["CTX_SIZE"]), (1, &json!("8192")), "the one build that changed");
        assert_eq!(
            planted.found(&changes.to_string()).is_empty(),
            cookie == &viewer,
            "a change hides what the whole picture does"
        );
        assert_eq!(changes["stateVersion"], json!(version(cookie)), "and names the version the page holds from now on");
    }
    for (cookie, held) in [(&admin, &less), (&viewer, &whole)] {
        let (_, answer) = door.get(cookie, &format!("/api/topology?since={held}"));
        assert!(
            answer.get("changesSince").is_none() && answer["nodes"].is_array(),
            "negative: the whole, not a change of another's"
        );
    }
}

/// A list whose file does not read is no empty list, and every account is told why in the same words: the file and the place in it.
#[test]
fn a_viewer_reads_why_a_list_is_not_known() {
    let planted = Planted::new("viewer-unread-lists");
    let door = &planted.door;
    let (admin, viewer) = (door.sign_in("admin"), door.sign_in("viewer"));
    let paths = &door.app.paths;
    for path in [&paths.agent_proxy_config_file, &paths.cloud_providers_file, &paths.provider_secrets_file] {
        let whole = std::fs::read_to_string(path).unwrap();
        std::fs::write(path, whole.trim_end().strip_suffix('}').unwrap()).unwrap();
    }
    let lists = |cookie: &str| door.get(cookie, "/api/topology").1["unreadLists"].clone();
    let (whole, told) = (lists(&admin), lists(&viewer));
    assert_eq!(whole.as_object().map(|lists| lists.len()), Some(3), "the condition: none of the three reads: {whole}");
    assert_eq!(told, whole);
    assert_eq!(planted.found(&whole.to_string()), BTreeSet::new(), "no word of a file is in it, for anybody");
}

/// Every account follows an installation. What its programs print is told to a viewer without the keys in it.
#[test]
fn a_viewer_follows_an_installation_and_reads_no_key_it_prints() {
    let door = Door::new("viewer-installation");
    let printed = |secret: &str| json!([format!("+ pip install --token {secret} vllm"), "Successfully installed"]);
    let job = json!({"running": false, "done": true, "rc": 0, "lines": printed("zq7-printed")}).to_string();
    let scout = StandIn::scout("box", move |_| StandIn::answer("200 OK", "", job.as_bytes()));
    door.app.admin.saving(|doc| {
        let machine = json!({"id": "box", "name": "box", "ip": "127.0.0.1", "agentUrl": scout.address(), "scoutVersion": "2.82.0",
                             "lastSeen": Door::NOW, "gpus": [], "llamaNodes": []});
        Topology::of(doc).hosts().insert("box".to_string(), machine);
    });
    let (admin, viewer) = (door.sign_in("admin"), door.sign_in("viewer"));
    for path in ["/api/fleet/llama-update-status", "/api/fleet/vllm/update-status", "/api/gpu-driver/update-status"] {
        let lines = |cookie: &str| door.get(cookie, &format!("{path}?hostId=box")).1["lines"].clone();
        assert_eq!(lines(&admin), printed("zq7-printed"), "{path}: an administrator reads them as they are");
        assert_eq!(lines(&viewer), printed(ViewerSight::MARK), "{path}");
    }
}

/// What opens an account, a build's log and an adapter's file are an administrator's: a viewer is told so, and nobody else is told anything.
#[test]
fn what_may_hold_a_key_whole_is_an_administrator_s() {
    let door = Planted::new("viewer-closed").door;
    let (admin, viewer) = (door.sign_in("admin"), door.sign_in("viewer"));
    for path in [
        "/api/cell-log",
        "/api/engine-ids/adapter/file",
        "/api/cloud-accounts/oauth/status",
        "/api/cloud-accounts/cabinet-pair-status",
        "/api/cloud-accounts/models",
        "/api/cloud-accounts/subscription-models",
        "/api/monitor/btop",
    ] {
        let refusal = json!({"error": "read-only account", "key": "onlyAdminSees", "params": {"path": path}});
        assert_eq!(door.get(&viewer, path), (403, refusal), "{path}");
        assert_eq!(door.get("", path).0, 401, "{path}: nobody signed in");
        assert_ne!(door.get(&admin, path).1["key"], json!("onlyAdminSees"), "{path}: an administrator reaches the route itself");
    }
    for path in ["/api/monitor/x/btop", "/api/monitor//btop", "/api/monitor/btop/"] {
        assert_eq!(
            door.get(&viewer, path),
            (404, json!({"error": "Unknown monitor"})),
            "{path}: no other spelling reaches a closed route"
        );
    }
    assert_eq!(door.get(&viewer, "/api/monitor/nvidia-smi").0, 200, "negative: the table of the cards is every account's");
    let key = |path: &str| {
        let (head, body) = door.ask(&viewer, "POST", path, "{}");
        (Door::status(&head), serde_json::from_str::<Value>(&body).unwrap().get("key").cloned())
    };
    assert_eq!(key("/api/llama-command-preview"), (403, Some(json!("onlyAdminSees"))), "the line of a build is read too");
    assert_eq!(key("/api/aliases/put"), (403, Some(json!("accountOnlyReads"))), "negative: a change has words of its own");
}
