//! What the switch of an on-demand group does to a machine (issue #302), apart from the rule and the steps of a swap: stop an assembly,
//! start one, ask whether it is ready, and write the marks to the proxy. A parameter of the switch, so that its steps are tested with
//! hands of the test's own and no machine (`switch_tests.rs`); the switch on a running controller has the scout's (`ScoutHands`).

use super::OnDemandGroups;
use super::disk_look::Looked;
use super::stopping::StopAsked;
use crate::app::App;
use crate::domain::runner::OtherPasses;
use crate::fleet::cell_ops::CellOps;
use crate::fleet::cell_talk::CellTalk;
use crate::fleet::machine_models::MachineModels;
use crate::fleet::reports::FleetReads;
use crate::fleet::scout::{ScoutCall, UnderWay};
use crate::fleet::server_cells::AssemblyRuns;
use crate::fleet::start::ScoutStart;
use crate::topology::RouterOutputs;
use rules::{AppError, Coerce};
use serde_json::{Value, json};

/// What a machine says of a start it took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readiness {
    /// It answered its health: the scout measured it ready (`ready`, issue #301), or it says so itself where the scout did not see it start. The
    /// one card it stands on, where its machine named one.
    Ready(Option<u32>),
    /// Its process ran and ended, in the machine's words, and the machine does not start it again.
    Failed(String),
    /// Its start came to no process, in the machine's words (#787): no file of its model, no room for it.
    Unmade(String),
    /// It fell as often in a row as its requests wait for (`ScoutHands::FALLS`), for the last time of this (#755).
    FellAgain(String),
    /// Its run is there, and did not answer its health yet: asked again at the next pass. So is one that fell once: its machine
    /// starts it again by itself (#755).
    NotYet,
    /// Its start is on its way, and no process of it runs yet: its files are looked for, or come.
    Coming,
    /// Somebody stopped it since that start (#755).
    Stopped,
    /// The machine names no run of it, and nobody stopped it: its start went with the machine's program (#755).
    Lost,
    /// The machine names no run of it, nor a start on its way, and is of before it said who was stopped.
    Absent,
    /// The machine did not answer: asked again at the next pass.
    Silent,
}

impl Readiness {
    /// Whether a process of the start ran, where the machine says so: what comes to nothing before one says nothing of the assembly's settings (#787).
    pub(super) fn ran(&self) -> Option<bool> {
        match self {
            Self::Failed(_) | Self::FellAgain(_) | Self::NotYet => Some(true),
            Self::Unmade(_) | Self::Coming => Some(false),
            Self::Ready(_) | Self::Stopped | Self::Lost | Self::Absent | Self::Silent => None,
        }
    }
}

/// What the files of a start say of it, before its machine is asked (#787). They lie in the libraries, whose disk may hang (#793).
#[derive(Debug, Clone)]
pub enum FilesSay {
    /// They were looked at: what keeps the start from being made, where anything does.
    Seen(Result<(), AppError>),
    /// Their disk has yet to answer: asked again at the next pass.
    NotYet,
    /// It has not answered for long, in words: nothing is started by them now.
    Silent(AppError),
}

/// The switch's hands.
pub trait CardHands: Send + Sync {
    /// Asks machine `host` to stop the assembly `cell`: what became of it is read off the answer, at this pass or at a later one.
    fn stop(&self, host: &str, cell: &str) -> StopAsked;
    /// What keeps the assembly `cell` from starting on card `card` of its group, where that shows before its machine is asked (#787). Whoever asks holds the
    /// groups, and waits for no disk (#793).
    fn can_start(&self, cell: &str, card: u32) -> FilesSay;
    /// Starts the assembly `cell`; the machine's words where it refused.
    fn start(&self, cell: &str) -> Result<(), AppError>;
    /// The same with `other` passes through its model's layers than its saved line asks: the start of a check of the nominations (#778).
    fn start_passes(&self, cell: &str, other: &OtherPasses) -> Result<(), AppError>;
    /// What machine `host` says now of the start of `cell`.
    fn readiness(&self, host: &str, cell: &str) -> Readiness;
    /// The marks written to the proxy: the routers' outputs rewritten.
    fn publish(&self);
    /// Hears machine `host` now, not at its next beat.
    fn report(&self, host: &str);
}

/// The hands of a running controller: the board's own buttons on a cell, and its scout's word.
pub struct ScoutHands<'app> {
    /// The controller.
    pub app: &'app App,
}

impl ScoutHands<'_> {
    /// How many starts in a row that did not take its requests wait for (#755). The first may be of a moment: the machine starts it again 10 s
    /// later, and that one is waited for. After the second they hear why.
    pub(super) const FALLS: i64 = 2;
    /// For so long the requests wait for a disk that does not answer. After it they hear why.
    const DISK_SECONDS: f64 = 30.0;

    /// What the word of `cell`'s run says of its start; none where the machine names no run of it, nor how one ended.
    fn of_run(&self, cell: &str, node: &Value) -> Option<Readiness> {
        let running = Coerce::truthy(node.get("running"));
        if running && node.get("ready").is_some_and(Value::is_object) {
            return Some(Readiness::Ready(Self::one_card(node)));
        }
        let said = |words: String| if words.is_empty() { format!("{cell} failed to start") } else { words };
        let crash = |key: &str| node.get("crash").and_then(|crash| crash.get(key));
        let words = AssemblyRuns::why_failed(node);
        if AssemblyRuns::falls(node) >= Self::FALLS {
            // Only the fall. A retry that made no process has its own words in crash.startFailed (#772).
            let fell = Coerce::stripped(crash("reason"));
            return Some(Readiness::FellAgain(said(if fell.is_empty() { words } else { fell })));
        }
        if Coerce::text(node.get("phase")) == "error" || (!running && !words.is_empty()) {
            return Some(match AssemblyRuns::owed(node) {
                true => Readiness::NotYet,
                false if AssemblyRuns::ran(node) => Readiness::Failed(said(words)),
                false => Readiness::Unmade(said(words)),
            });
        }
        if running && node.get(MachineModels::LOADING) != Some(&Value::Bool(true)) {
            // Its scout did not see it start, and says neither that it loads nor that it got ready: it took it over after its own restart.
            let healthy = CellTalk::of(self.app).healthy(cell, Some(node));
            return Some(if healthy { Readiness::Ready(None) } else { Readiness::NotYet });
        }
        if AssemblyRuns::up(node) {
            return Some(if running { Readiness::NotYet } else { Readiness::Coming });
        }
        let ended = node.get("exitCode").is_some_and(|code| !code.is_null());
        ended.then(|| Readiness::Failed(format!("{cell} ended by itself before it was ready")))
    }

    /// The one card a ready run holds memory of, by the board's number; none of a run on several, or on none.
    fn one_card(node: &Value) -> Option<u32> {
        let rows = node.get("ready")?.get("vramMiB")?.as_array()?;
        let mut held = rows.iter().filter(|row| row.get("mib").and_then(Value::as_f64).is_some_and(|mib| mib > 0.0));
        let one = held.next().filter(|_| held.next().is_none())?;
        one.get("card")?.as_u64().and_then(|card| u32::try_from(card).ok())
    }

    /// The words of an action the machine refused: its own, else the answer whole.
    fn refusal(said: &Value) -> String {
        let error = said.get("result").and_then(|result| result.get("error")).filter(|error| Coerce::truthy(Some(*error)));
        let short = said.get("short").filter(|short| Coerce::truthy(Some(*short)));
        error.or(short).map_or_else(|| said.to_string(), |words| Coerce::str_of(Some(words)))
    }

    /// Stops `cell` on machine `host`, the one its caller read under its lock: a move of the assembly a moment later sends no stop after it. Waits for the
    /// machine, up to 40 s.
    pub(super) fn stop_on(&self, host: &str, cell: &str) -> Result<(), AppError> {
        let said = ScoutStart::of(self.app).stop(&json!({"hostId": host, "cellId": cell}))?;
        if Coerce::truthy(said.get("ok")) { Ok(()) } else { Err(AppError::new(Self::refusal(&said))) }
    }

    /// The full refusal for a caller that can display a translated reason.
    pub(crate) fn act(&self, cell: &str, action: &str) -> Result<(), AppError> {
        Self::done(CellOps::of(self.app).act(&json!({"cellId": cell, "action": action}), false))
    }

    fn done(said: Result<Value, AppError>) -> Result<(), AppError> {
        match said {
            Ok(said) if Coerce::truthy(said.get("ok")) => Ok(()),
            Ok(said) => Err(AppError::new(Self::refusal(&said))),
            // Somebody else's start of the same moment, and the machine makes one of the two (#755): the group waits for that one.
            Err(refusal) if UnderWay::is(&refusal) => Ok(()),
            Err(error) => Err(error),
        }
    }
}

impl CardHands for ScoutHands<'_> {
    fn stop(&self, host: &str, cell: &str) -> StopAsked {
        let (host, cell) = (host.to_string(), cell.to_string());
        StopAsked::on_its_way(self.app, move |app| ScoutHands { app }.stop_on(&host, &cell))
    }

    fn can_start(&self, cell: &str, card: u32) -> FilesSay {
        let (at, cell) = (format!("{cell} on {card}"), cell.to_string());
        let looked = self.app.on_demand.disk.starts.take(self.app, &at, move |app| {
            let slot = OnDemandGroups::of(app).slot_on(&cell, card);
            // One its group puts on no such card is refused by its start, in the start's words.
            slot.map_or(Ok(()), |slot| CellOps::of(app).check_start(&cell, &slot))
        });
        match looked {
            Looked::Seen(said) => FilesSay::Seen(said),
            Looked::UnderWay(since) if self.app.now() - since < Self::DISK_SECONDS => FilesSay::NotYet,
            Looked::UnderWay(_) => {
                let why = AppError::with_status("the disk with the model files does not answer", 503);
                FilesSay::Silent(why.said("modelDiskSilent", [] as [(&str, &str); 0]))
            }
            Looked::Broken => FilesSay::Silent(AppError::with_status("the look at the model files broke off", 503)),
        }
    }

    fn start(&self, cell: &str) -> Result<(), AppError> {
        self.act(cell, "start")
    }

    fn start_passes(&self, cell: &str, other: &OtherPasses) -> Result<(), AppError> {
        Self::done(CellOps::of(self.app).start_passes(cell, other))
    }

    fn readiness(&self, host: &str, cell: &str) -> Readiness {
        let Ok(scout) = ScoutCall::of_host(self.app, host) else {
            return Readiness::Silent;
        };
        let said = scout.read("/api/llama-node/status", 5);
        let Some(nodes) = said.get("nodes").and_then(Value::as_array) else {
            return Readiness::Silent;
        };
        let node = nodes.iter().find(|node| node.get("id").and_then(Value::as_str) == Some(cell));
        node.and_then(|node| self.of_run(cell, node)).unwrap_or_else(|| match said.get("stopped").and_then(Value::as_array) {
            Some(stopped) if stopped.iter().any(|one| one.as_str() == Some(cell)) => Readiness::Stopped,
            Some(_) => Readiness::Lost,
            None => Readiness::Absent,
        })
    }

    fn publish(&self) {
        RouterOutputs::follow(self.app);
    }

    fn report(&self, host: &str) {
        // One that does not answer is heard at its next beat; the group waits as before.
        drop(FleetReads::of(self.app).pull(host));
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine_ids::EngineIds;
    use crate::tests::{HandClock, StandIn, TestApp, TestFolder};

    /// One look of a stand-in machine at the cell `c1`, by the whole answer of its `/api/llama-node/status`; and what its door says of the cell's
    /// health, where the answer names a run nobody measured.
    fn looked(name: &str, looks: &[(Value, u16, Readiness)]) {
        looked_on(name, None, looks);
    }

    /// The same of a cell on an engine ID that starts by its own line and says at `line` that it is ready; at `/health`, llama.cpp's, with none.
    fn looked_on(name: &str, line: Option<&str>, looks: &[(Value, u16, Readiness)]) {
        let folder = TestFolder::new(&format!("hands-{name}"));
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let mut slot = json!({"hostId": "hotel", "config": {"MODEL_FILE": "a.gguf"}});
        if let Some(health) = line {
            let command = "{home}/serve --host {host} --port {port} --model {model}";
            let said = json!({"engine": "lineengine", "version": {"kind": "exact", "value": "v1.0"}, "launch": {"command": command, "health": health}});
            let number = app.admin.saving(|doc| EngineIds::put(doc, &app.runners, &said).unwrap()["engineId"]["number"].clone());
            slot = json!({"hostId": "hotel", "engineId": number, "config": {"RUNNER": "lineengine", "MODEL_FILE": "a.gguf"}});
        }
        for (said, health, word) in looks {
            let target = said["nodes"][1]["healthPath"].as_str().or(line).unwrap_or("/health");
            let door = format!("/api/cell/c1{target}");
            let (status, health, door) = (said.clone(), *health, door.clone());
            let scout = StandIn::serving_at_once(move |request| {
                let path = request.split_whitespace().nth(1).unwrap_or_default().to_string();
                if path == "/api/llama-node/status" {
                    return StandIn::answer("200 OK", "", status.to_string().as_bytes());
                }
                assert_eq!(path, door, "nothing else is asked");
                StandIn::answer(&format!("{health} Said"), "", b"{}")
            });
            // The group's direct reply may precede the report the board keeps.
            let mut previous = said["nodes"].clone();
            if let Some(node) = previous.get_mut(1) {
                Coerce::take(node, "healthPath");
                if let Some(listening) = node.get("listening").and_then(Value::as_bool) {
                    node["listening"] = json!(!listening);
                }
            }
            app.admin.change(|doc| {
                doc["topology"]["hosts"]["hotel"] = json!({"agentUrl": scout.address(), "llamaNodes": previous});
                doc["topology"]["serverSlots"]["c1"] = slot.clone();
            });
            assert_eq!(ScoutHands { app: &app }.readiness("hotel", "c1"), *word, "{said}, health {health}");
        }
    }

    fn of_node(fields: &Value) -> Value {
        let mut node = json!({"id": "c1", "running": false, "phase": "", "lastError": ""});
        Coerce::extend(&mut node, fields);
        json!({"ok": true, "nodes": [{"id": "c0", "running": true, "phase": "running", "ready": {"at": 1}}, node], "stopped": []})
    }

    #[test]
    fn a_recovered_run_keeps_its_address_after_the_engine_changed() {
        let node = of_node(&json!({"running":true,"adopted":true,"listening":true,"healthPath":"/original"}));
        looked_on("recovered", Some("/changed"), &[(node, 200, Readiness::Ready(None))]);
        let port = |up: bool| of_node(&json!({"running":true,"adopted":true,"listening":up,"healthPath":""}));
        looked_on(
            "recovered-port",
            Some("/changed"),
            &[(port(false), 200, Readiness::NotYet), (port(true), 503, Readiness::Ready(None))],
        );
    }

    /// Each word of a scout on a start, as its `/api/llama-node/status` says it. A machine that is silent, and one that names no run, are two
    /// words: only the second says a refused start befell the assembly itself (#751).
    #[test]
    fn a_start_is_what_its_machine_says_of_it() {
        let failed = |words: &str| Readiness::Failed(words.to_string());
        let unmade = |words: &str| Readiness::Unmade(words.to_string());
        let rows = [
            (json!({"running": true, "phase": "running", "ready": {"at": 990}}), Readiness::Ready(None)),
            (json!({"running": true, "phase": "running", "loading": true}), Readiness::NotYet),
            (json!({"phase": "downloading"}), Readiness::Coming),
            (json!({"phase": "loading"}), Readiness::Coming),
            (json!({"phase": "error", "lastError": "model file not found"}), unmade("model file not found")),
            (json!({"phase": "error"}), unmade("c1 failed to start")),
            (json!({"lastError": "no room for it"}), unmade("no room for it")),
            (json!({"exitCode": 0, "crashed": false, "lastError": "ended with 0"}), failed("ended with 0")),
            (json!({"exitCode": 0, "crashed": false}), failed("c1 ended by itself before it was ready")),
        ];
        looked("words", &rows.map(|(fields, word)| (of_node(&fields), 503, word)));
        let folder = TestFolder::new("hands-silent");
        let app = TestApp::with_clock(&folder.path, &[], HandClock::at(1_000));
        let hands = ScoutHands { app: &app };
        assert_eq!(hands.readiness("india", "c1"), Readiness::Silent, "never heard");
        app.admin.change(|doc| doc["topology"]["hosts"]["hotel"] = json!({"agentUrl": "http://127.0.0.1:1"}));
        assert_eq!(hands.readiness("hotel", "c1"), Readiness::Silent, "nobody listens there");
        let broken = StandIn::table(vec![(
            "/api/llama-node/status".to_string(),
            "500 Internal Server Error".to_string(),
            String::new(),
            b"{\"error\": \"no\"}".to_vec(),
        )]);
        app.admin.change(|doc| doc["topology"]["hosts"]["hotel"] = json!({"agentUrl": broken.address()}));
        assert_eq!(hands.readiness("hotel", "c1"), Readiness::Silent);
    }

    /// Trap 6 of #755: a run that fell once is started again by its machine, and is waited for; one that fell twice in a row is not, though its
    /// third start loads. A scout of before says no such count: which start it owes says it.
    #[test]
    fn a_run_that_fell_once_is_on_its_way_and_one_that_fell_twice_is_not() {
        let reason = "CUDA error: out of memory";
        let again = Readiness::FellAgain(reason.to_string());
        let dead = json!({"phase": "error", "crashed": true, "exitCode": 1, "lastError": reason});
        let third = json!({"running": true, "phase": "running", "loading": true});
        let with = |fields: &Value, crash: Value| {
            let mut node = fields.clone();
            Coerce::put(&mut node, "crash", crash);
            of_node(&node)
        };
        let words = "never ready in 4 starts — not restarting it: CUDA error: out of memory";
        let over = json!({"phase": "error", "crashed": true, "exitCode": 1, "lastError": words});
        let down = "the on-demand group g1 has no place for c1 now: it does not start again by itself, and a request starts it in its turn";
        let refused = json!({"error": down, "key": "onDemandStartAfterFall", "params": {"cell": "c1", "group": "g1"}});
        looked(
            "falls",
            &[
                (of_node(&dead), 503, Readiness::NotYet),
                (with(&dead, json!({"count": 1, "failedInRow": 1, "retryTry": 2, "reason": reason})), 503, Readiness::NotYet),
                (with(&third, json!({"count": 1, "failedInRow": 1, "retryTry": 2, "reason": reason})), 503, Readiness::NotYet),
                // A failed retry is not the cause of the fall (#772).
                (
                    with(&dead, json!({"count": 1, "failedInRow": 2, "reason": reason, "startFailed": "no file"})),
                    503,
                    again.clone(),
                ),
                (with(&dead, json!({"count": 2, "failedInRow": 2, "retryTry": 3, "reason": reason})), 503, again.clone()),
                (with(&third, json!({"count": 2, "failedInRow": 2, "retryTry": 3, "reason": reason})), 503, again.clone()),
                (with(&dead, json!({"count": 9, "failedInRow": 1, "retryTry": 10, "reason": reason})), 503, Readiness::NotYet),
                (with(&dead, json!({"count": 1, "retryTry": 2, "reason": reason})), 503, Readiness::NotYet),
                (with(&dead, json!({"count": 2, "retryTry": 3, "reason": reason})), 503, again.clone()),
                (with(&over, json!({"count": 4, "failedInRow": 4, "gaveUp": true, "reason": reason})), 503, again),
                // It fell a moment ago and its machine counts that at its next look: the note is of the fall before, and owes nothing since the
                // port of the start after it was heard, as llama.cpp's is while the model still loads.
                (with(&dead, json!({"count": 1, "failedInRow": 1, "reason": reason})), 503, Readiness::NotYet),
                (
                    with(&json!({"exitCode": 0, "crashed": false, "lastError": reason}), json!({"count": 1, "failedInRow": 1})),
                    503,
                    Readiness::Failed(reason.to_string()),
                ),
                (
                    with(&over, json!({"count": 1, "failedInRow": 1, "gaveUp": true, "reason": reason})),
                    503,
                    Readiness::Failed(words.to_string()),
                ),
                // Its group did not let the machine bring it back, and that stands behind the reason by the numbers of the cell and the group.
                (
                    with(
                        &json!({"phase": "error", "crashed": true, "exitCode": 1, "lastError": format!("{reason} — not restarting it: {down}")}),
                        json!({"count": 1, "failedInRow": 1, "gaveUp": true, "reason": reason, "refused": refused}),
                    ),
                    503,
                    Readiness::Failed(reason.to_string()),
                ),
                (
                    with(
                        &json!({"running": true, "phase": "running", "ready": {"at": 990}}),
                        json!({"count": 2, "failedInRow": 2}),
                    ),
                    503,
                    Readiness::Ready(None),
                ),
            ],
        );
    }

    /// Trap 1 of #755: a run its scout took over after a restart is neither measured nor said to load, for nobody there saw it start. Its own
    /// health says it, through the scout's door. Stopped between the two questions it is no more, and the door itself answers so, 404 or 409: that is
    /// no health of the run. The stand opened the card of a dead model by such an answer.
    #[test]
    fn a_run_its_scout_took_over_is_asked_its_health() {
        let taken = of_node(&json!({"running": true, "phase": "running", "adopted": true, "listening": true}));
        let loading = of_node(&json!({"running": true, "phase": "running", "loading": true}));
        looked(
            "taken-over",
            &[
                (taken.clone(), 503, Readiness::NotYet),
                (taken.clone(), 404, Readiness::NotYet),
                (taken.clone(), 409, Readiness::NotYet),
                (taken.clone(), 200, Readiness::Ready(None)),
                (loading, 200, Readiness::NotYet),
            ],
        );
        // The reader's Important 1 on !1236: one on an engine ID's own line says it where the line does. Its engine is in no catalog and names no
        // address, so nobody asked, and it was ready as soon as its port listened: a request went to a model that loads for minutes.
        looked_on(
            "taken-over-on-a-line",
            Some("/readyz"),
            &[
                (taken.clone(), 503, Readiness::NotYet),
                (taken.clone(), 404, Readiness::NotYet),
                (taken, 200, Readiness::Ready(None)),
            ],
        );
    }

    /// Trap 8 of #755: the machine names the card its run stands on. Of a run on two cards, or on none, no one card is said.
    #[test]
    fn a_ready_run_says_the_one_card_it_stands_on() {
        let on = |rows: Value| of_node(&json!({"running": true, "phase": "running", "ready": {"at": 990, "vramMiB": rows}}));
        looked(
            "card",
            &[
                (on(json!([{"card": 1, "mib": 9_000}])), 503, Readiness::Ready(Some(1))),
                (on(json!([{"card": 0, "mib": 0}, {"card": 1, "mib": 9_000}])), 503, Readiness::Ready(Some(1))),
                (on(json!([{"card": 0, "mib": 9_000}, {"card": 1, "mib": 9_000}])), 503, Readiness::Ready(None)),
                (on(json!([])), 503, Readiness::Ready(None)),
                (on(Value::Null), 503, Readiness::Ready(None)),
            ],
        );
    }

    /// Error 4 and trap 11 of #755: who was stopped its machine says by a list; a start gone without a stop is lost with its program. A scout of
    /// before has no list, and says neither.
    #[test]
    fn a_run_that_is_gone_was_stopped_or_lost_only_by_a_machine_that_says_who_was_stopped() {
        let gone = |stopped: Value| json!({"ok": true, "nodes": [], "stopped": stopped});
        let idle = |stopped: Value| {
            let mut said = of_node(&json!({}));
            Coerce::put(&mut said, "stopped", stopped);
            said
        };
        let up = |stopped: Value| {
            let mut said = of_node(&json!({"phase": "resolving"}));
            Coerce::put(&mut said, "stopped", stopped);
            said
        };
        looked(
            "gone",
            &[
                (gone(json!(["c1"])), 503, Readiness::Stopped),
                (idle(json!(["c0", "c1"])), 503, Readiness::Stopped),
                (gone(json!(["c0"])), 503, Readiness::Lost),
                (gone(json!([])), 503, Readiness::Lost),
                (json!({"ok": true, "nodes": []}), 503, Readiness::Absent),
                (up(json!(["c1"])), 503, Readiness::Coming),
            ],
        );
    }
}
