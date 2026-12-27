//! The controller starts a saved assembly on either of the group's cards. Only the scout is a stand-in.
use super::*;
use crate::domain::build_fields::Field;
use crate::domain::engine_choices::EnginePins;
use crate::domain::engine_ids::EngineIds;
use crate::fleet::server_cells::RunEngine;
use crate::topology::server::TopologyServer;
use rules::Coerce;

struct Machine {
    stand: Stand,
    door: OnceLock<String>,
    starts: Mutex<Vec<Value>>,
}

impl Machine {
    fn report(&self) -> Value {
        let now = self.stand.clock.epoch() as i64 + AHEAD;
        let count = self.starts.lock().unwrap().len() as i64;
        let runs = (count > 0).then(|| Run(cards::SMALL, 70 + count, 1, None).node(now));
        let mut said = cards::payload(runs.into_iter().collect(), 10.0);
        for card in 0..2 {
            said["gpus"][card]["memoryFreeMiB"] = json!(24_000);
        }
        said["time"] = json!(now);
        said["gpusReadAt"] = json!(now);
        said["scoutVersion"] = json!("2.99.0");
        said["installedEngines"] = PinsHeld::list(&self.stand.app.runners);
        said["agentUrl"] = json!(self.door.get());
        said["controllerUrl"] = json!("http://controller.test");
        said
    }

    fn tell(&self) {
        FleetReads::of(&self.stand.app).record(&self.report(), false).unwrap();
    }

    fn set(&self, key: &str, value: Value) {
        self.stand.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let slot = topology.find_slot(cards::SMALL).unwrap();
            Coerce::put(&mut slot["config"], key, value);
        });
    }

    fn pending(&self) -> Value {
        let app = &self.stand.app;
        app.admin.saving(|doc| Coerce::put(&mut Topology::of(doc).hosts()["hotel"], "ip", json!("127.0.0.1")));
        let board = TopologyServer::of(app).state();
        let row = board["llamaServers"].as_array().unwrap().iter().find(|row| row["cellId"] == cards::SMALL).unwrap();
        assert_eq!(Field::DEVICE.in_value(&row["slotConfig"]), Some(&json!("CUDA1")));
        row["restartPending"].clone()
    }

    fn launch(&self, action: &str, card: u32) {
        let body = json!({"cellId": cards::SMALL, "action": action});
        let answer = CellOps::of(&self.stand.app).act(&body, false).map_err(|error| error.message).unwrap();
        assert_eq!(answer["ok"], true, "{answer}");
        let sent = self.starts.lock().unwrap();
        assert_eq!(Field::DEVICE.in_value(&sent.last().unwrap()["config"]), Some(&json!(format!("CUDA{card}"))));
    }

    fn with(name: &str, card: u32, before_reply: fn(&Self) -> Option<u16>, check: impl FnOnce(&Self)) {
        let machine = Arc::new(Self { stand: cards::stand(name), door: OnceLock::new(), starts: Mutex::default() });
        cards::group(&machine.stand, card, &[cards::SMALL]);
        let host = Arc::clone(&machine);
        let scout = StandIn::scout("hotel", move |request| {
            let reply = match request.split_whitespace().nth(1) {
                Some("/api/llama-node/start") => {
                    let payload = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
                    host.starts.lock().unwrap().push(payload);
                    let lease = before_reply(&host).map_or_else(|| 22_070 + host.starts.lock().unwrap().len(), usize::from);
                    json!({"ok":true, "port":lease})
                }
                Some("/api/llama-node/stop") => json!({"ok":true}),
                _ => host.report(),
            };
            StandIn::answer("200 OK", "Content-Type: application/json\r\n", reply.to_string().as_bytes())
        });
        machine.door.set(scout.address().to_string()).unwrap();
        machine.tell();
        OnDemandGroups::of(&machine.stand.app).place(cards::SMALL, card).unwrap();
        machine.launch("start", card);
        check(&machine);
    }
}

#[test]
fn restart_ignores_the_card_assigned_by_the_group() {
    for card in [1, 0] {
        Machine::with(
            &format!("restart-{card}"),
            card,
            |_| None,
            |machine| {
                assert_eq!(machine.pending(), false, "after starting on card {card}");
                machine.tell();
                assert_eq!(machine.pending(), false);
                machine.launch("restart", card);
                assert_eq!(machine.pending(), false);
            },
        );
    }
}

#[test]
fn restart_distinguishes_the_defaults_of_switches() {
    Machine::with(
        "restart-defaults",
        1,
        |_| None,
        |machine| {
            assert_eq!(machine.pending(), false);
            machine.set("ENABLE_AGENT", json!("1"));
            assert_eq!(machine.pending(), true);
            machine.set("ENABLE_AGENT", json!("0"));
            assert_eq!(machine.pending(), false, "off again");
            machine.set("trainLayout", json!({}));
            machine.set("ENV", json!(""));
            assert_eq!(machine.pending(), false);
            for (key, said, waits) in [
                ("MEMORY_CEILING_GB", "16", true),
                ("ENV", "MODE=one", true),
                // The build is on values: its start reads this switch there and never this field (#787).
                ("KV_OFFLOAD", "0", false),
            ] {
                machine.set(key, json!(said));
                assert_eq!(machine.pending(), waits, "{key}");
                machine.set(key, json!(""));
                assert_eq!(machine.pending(), false, "{key}");
            }
        },
    );
}

#[test]
fn restart_sees_an_edit_before_the_first_report() {
    for early in [false, true] {
        let save = |m: &Machine| {
            m.set("ENABLE_AGENT", json!("1"));
            None
        };
        let report = |m: &Machine| {
            m.set("ENABLE_AGENT", json!("1"));
            m.tell();
            None
        };
        Machine::with(&format!("restart-race-{early}"), 1, if early { report } else { save }, |machine| {
            assert_eq!(machine.pending(), true, "early report {early}");
            machine.set("ENABLE_AGENT", json!("0"));
            assert_eq!(machine.pending(), false);
        });
    }
}

/// What the process goes on is what was sent: its engine ID may name another version by the time the machine answers (#787), and the first report may come before
/// that answer.
#[test]
fn a_run_is_of_the_version_it_was_sent_on() {
    fn moved(machine: &Machine) -> Option<u16> {
        let app = &machine.stand.app;
        app.admin.saving(|doc| {
            let row = EngineIds::ensure_for_engine(doc, &app.runners, "llama-server").unwrap();
            let said = json!({"number": row.number, "engine": "llama-server", "version": {"kind": "exact", "value": "v9.9"}});
            EngineIds::put(doc, &app.runners, &said).unwrap();
        });
        None
    }
    fn moved_and_reported(machine: &Machine) -> Option<u16> {
        moved(machine);
        machine.tell();
        None
    }
    for early in [false, true] {
        Machine::with(&format!("restart-version-{early}"), 1, if early { moved_and_reported } else { moved }, |machine| {
            let app = &machine.stand.app;
            let ran = || {
                machine.tell();
                app.admin.read(|doc| RunEngine::kept(&doc["topology"]["serverSlots"][cards::SMALL])).unwrap().version
            };
            let pin = app.admin.read(|doc| EnginePins::of(doc, &app.runners).unwrap().pin("llama-server").map(str::to_string));
            assert!(pin.is_some() && pin.as_deref() != Some("v9.9"), "{pin:?}");
            assert_eq!(ran(), pin, "sent before the ID was moved, early report {early}");
            machine.starts.lock().unwrap().push(Value::Null);
            assert_eq!(ran().as_deref(), Some("v9.9"), "negative: its machine started it again by itself, early report {early}");
        });
    }
}

/// A different lease means the machine started the edited record, not this controller's request.
#[test]
fn restart_checks_the_port_of_the_reported_run() {
    Machine::with(
        "restart-port",
        1,
        |m| {
            m.set("ENABLE_AGENT", json!("1"));
            Some(22_099)
        },
        |machine| assert_eq!(machine.pending(), false),
    );
}

/// The temporary check and the saved launch both use the group's card. A save while the scout is answering either
/// request must be compared with the build read before sending that request.
#[test]
fn restart_tracks_the_saved_build_through_a_quiet_check_and_return() {
    use crate::domain::runner::{CheckRun, OtherPasses};

    Machine::with(
        "restart-quiet-return",
        0,
        |machine| {
            let count = machine.starts.lock().unwrap().len();
            if count > 1 {
                machine.set("ENABLE_AGENT", json!(if count == 2 { "1" } else { "0" }));
            }
            None
        },
        |machine| {
            let ops = CellOps::of(&machine.stand.app);
            let quiet = OtherPasses { run: CheckRun::Quiet(None), words: None };
            ops.takes_passes(cards::SMALL, &quiet).unwrap();
            let answer = ops.start_passes(cards::SMALL, &quiet).unwrap();
            assert_eq!(answer["ok"], true);
            assert_eq!(machine.pending(), true, "edited before the check's first report");
            machine.launch("restart", 0);
            assert_eq!(machine.pending(), true, "edited before the returning build's first report");
            machine.set("ENABLE_AGENT", json!("1"));
            assert_eq!(machine.pending(), false);
            let orders = machine.starts.lock().unwrap();
            assert_eq!(orders.len(), 3);
            assert_eq!(orders[1]["quietCheck"], true);
            assert_eq!(Field::DEVICE.in_value(&orders[1]["config"]), Some(&json!("CUDA0")));
            assert!(orders[2].get("quietCheck").is_none());
            assert_eq!(Field::ENABLE_AGENT.in_value(&orders[2]["config"]), Some(&json!("1")));
        },
    );
}
