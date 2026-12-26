//! What the machine's list says of a model while its cells load (issue #751): cells of the test's own, each a real process that only sleeps.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing, reason = "a test may stop where it found something wrong")]

use super::*;
use crate::cells::ready::ReadyNote;
use crate::cells::ready::tests::Tools;
use crate::cells::records::NewRecord;
use crate::commands::Commands;
use crate::entry::machine_entry::{Forwarded, MachineEntry};
use crate::errors::AppError;
use crate::http_client::HttpClient;
use crate::refused::Refused;
use crate::tests::{AtNextLook, HandClock, NoTools, StandIn, TestCells, TestFolder};
use os::Signals;
use os::clock::Clock;
use rules::RunReady;
use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;
use wire::{Headers, RequestHead};

/// The models of a machine whose controller answers nobody.
struct Rig {
    folder: TestFolder,
    cells: Arc<Cells>,
    models: MachineModels,
}

impl Rig {
    fn new(name: &str) -> Self {
        Self::by(name, HandClock::at(1_000))
    }

    /// The same, its cells by `clock`.
    fn by(name: &str, clock: Arc<dyn Clock>) -> Self {
        Self::with(name, "http://127.0.0.1:9", Arc::new(NoTools), clock)
    }

    /// A machine of these tools, its controller at `controller`.
    fn with(name: &str, controller: &str, tools: Arc<dyn Commands>, clock: Arc<dyn Clock>) -> Self {
        let folder = TestFolder::new(&format!("models-{name}"));
        let TestCells { state, cells } = TestCells::with(&folder, controller, tools, clock);
        let autostart = Arc::new(Autostart::new(Arc::clone(&state), Arc::clone(&cells), HandClock::at(1_000)));
        let models =
            MachineModels::new(Arc::clone(&cells), autostart, Arc::clone(&cells.config), Arc::new(KnownCells::new(state)));
        Self { folder, cells, models }
    }

    /// The controller's answer to a heartbeat: the cells it keeps for the machine, each with the name its settings give its model now.
    fn keeps(&self, cells: &[(&str, &str)]) {
        let row = |(id, model): &(&str, &str)| json!({"id": id, "config": {"MODEL_NAME": model}, "modelPath": "m/file.gguf"});
        self.models.known.take(&json!({"ok": true, "cells": cells.iter().map(row).collect::<Vec<_>>()}));
    }

    /// What the list calls the model of `cell`, and its state.
    fn called(&self, cell: &str) -> (String, &'static str) {
        let copies = self.models.cells_now();
        let copy = copies.into_iter().find(|copy| copy.id == cell).unwrap();
        (copy.name, copy.state)
    }

    /// The start of `cell` as the controller asks for it, `carries` beside or in place of what each start of its kind has.
    fn asked(&self, cell: &str, kind: &str, model: &str, carries: &Value) -> Result<Value, AppError> {
        let mut asked = json!({"cellId": cell, "ports": {"base": 23_990, "upper": 23_999}, "config": {"MODEL_NAME": model}, "cacheModels": false});
        let of_kind = match kind {
            "llama" => json!({"modelPath": "m/file.gguf", "args": ["--model", "{{MODEL_PATH}}"]}),
            _ => json!({"cellKind": "command", "command": "exec sleep 30", "shellLine": "exec sleep 30", "modelFiles": []}),
        };
        for (key, value) in of_kind.as_object().into_iter().chain(carries.as_object()).flatten() {
            asked[key] = value.clone();
        }
        Cells::start(&self.cells, asked.as_object().unwrap().clone())
    }

    /// The start of `cell` went to its end, or its run did.
    fn failed(&self, cell: &str) {
        for _ in 0..1000 {
            if self.called(cell).1 == "failed" {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("{cell} did not fail in 10 s: {:?}", self.cells.table.startup(cell));
    }

    /// Starts a cell of the model `model` and waits for its process and its record.
    fn started(&self, cell: &str, model: &str) -> (Arc<Cell>, Refused) {
        let silent = Refused::new();
        (self.started_on(silent.address().port(), cell, model), silent)
    }

    /// The same, its server at `port`.
    fn started_on(&self, port: u16, cell: &str, model: &str) -> Arc<Cell> {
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
    let (first, _first_port) = rig.started("c0a1b2c3d", "gemma");
    assert_eq!(rig.said("gemma"), json!(["running", true, [["c0a1b2c3d", "running", true]]]), "one copy, on its way");
    let (second, _second_port) = rig.started("c0a1b2c3e", "gemma");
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

/// Two copies of one model on one machine, the second busy, the first on its way (#772): a server that loads says of no work, and the request went to it to be refused.
#[test]
fn a_request_goes_past_a_copy_that_loads_while_another_answers() {
    let rig = Rig::new("past-loading");
    let [first, second] = [("first", 0), ("second", 3)].map(|(name, busy)| {
        StandIn::serving(move |head| match head.split(' ').nth(1) {
            Some("/metrics") => StandIn::answer("200 OK", format!("llamacpp:requests_processing {busy}\n").as_bytes()),
            Some("/v1/chat/completions") => StandIn::answer("200 OK", name.as_bytes()),
            _ => StandIn::answer("404 Not Found", b"{}"),
        })
    });
    let start = |server: &StandIn, cell: &str| {
        rig.started_on(server.address().rsplit(':').next().unwrap().parse().unwrap(), cell, "gemma")
    };
    let cells = [start(&first, "c0a1b2c3d"), start(&second, "c0a1b2c3e")];
    let Rig { folder: _folder, cells: all, models } = rig;
    let entry = MachineEntry::new(Arc::new(models), all, Arc::new(HttpClient::new()));
    let head = RequestHead { method: "POST".to_string(), target: "/v1/chat/completions".to_string(), headers: Headers::new() };
    let line = TcpListener::bind("127.0.0.1:0").unwrap();
    let waits = TcpStream::connect(line.local_addr().unwrap()).unwrap();
    let (client, _) = line.accept().unwrap();
    let asked = || match entry.forward(&head, br#"{"model": "gemma"}"#.to_vec(), &client) {
        Forwarded::Answer(_, mut body) => {
            let mut said = String::new();
            body.read_to_string(&mut said).unwrap();
            said
        }
        Forwarded::Refused(why, status) => panic!("{status}: {why}"),
    };
    assert_eq!([asked(), asked()], ["first", "first"], "negative: both load, and the least busy one says so itself");
    Rig::answers(&cells[1]);
    assert_eq!([asked(), asked()], ["second", "second"], "busy as it is, it answers");
    Rig::answers(&cells[0]);
    assert_eq!([asked(), asked()], ["first", "first"], "both answer: the least busy one, as before");
    drop(waits);
    for cell in cells {
        cell.process.stop();
    }
}

/// Two copies of one model on one machine, and one of them hangs (#772). It says nothing of its work, and that was taken for no work at all: requests went
/// to it rather than to the copy that answers. When neither says anything, they take turns as before.
#[test]
fn a_request_goes_past_a_copy_that_does_not_say_its_work_while_another_does() {
    let rig = Rig::new("past-hanging");
    let hangs = [Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false))];
    let servers = [("first", &hangs[0]), ("second", &hangs[1])].map(|(name, hangs)| {
        let hangs = Arc::clone(hangs);
        StandIn::serving(move |head| match head.split(' ').nth(1) {
            // It takes the question, and longer than it is waited for.
            Some("/metrics") if hangs.load(Ordering::SeqCst) => {
                std::thread::sleep(Duration::from_millis(1_200));
                Vec::new()
            }
            Some("/metrics") => StandIn::answer("200 OK", b"llamacpp:requests_processing 3\n"),
            Some("/v1/chat/completions") => StandIn::answer("200 OK", name.as_bytes()),
            _ => StandIn::answer("404 Not Found", b"{}"),
        })
    });
    let ports = servers.each_ref().map(|server| server.address().rsplit(':').next().unwrap().parse::<u16>().unwrap());
    let cells = [("c0a1b2c3d", ports[0]), ("c0a1b2c3e", ports[1])].map(|(cell, port)| rig.started_on(port, cell, "gemma"));
    cells.iter().for_each(|cell| Rig::answers(cell));
    let Rig { folder: _folder, cells: all, models } = rig;
    let entry = MachineEntry::new(Arc::new(models), Arc::clone(&all), Arc::new(HttpClient::new()));
    let head = RequestHead { method: "POST".to_string(), target: "/v1/chat/completions".to_string(), headers: Headers::new() };
    let line = TcpListener::bind("127.0.0.1:0").unwrap();
    let waits = TcpStream::connect(line.local_addr().unwrap()).unwrap();
    let (client, _) = line.accept().unwrap();
    let asked = || match entry.forward(&head, br#"{"model": "gemma"}"#.to_vec(), &client) {
        Forwarded::Answer(_, mut body) => {
            let mut said = String::new();
            body.read_to_string(&mut said).unwrap();
            said
        }
        Forwarded::Refused(why, status) => panic!("{status}: {why}"),
    };
    assert_eq!([asked(), asked(), asked(), asked()], ["second"; 4], "three requests are more than a silence");
    hangs[1].store(true, Ordering::SeqCst);
    ports.iter().for_each(|port| all.probe.forget(i64::from(*port)));
    let mut both = [asked(), asked()];
    both.sort();
    assert_eq!(both, ["first", "second"], "negative: neither says, and they take turns");
    drop(waits);
    for cell in cells {
        cell.process.stop();
    }
}

/// Issue #781: the server of each model was asked for its places on the way of every request of the machine, so a request for one model waited two
/// seconds and more for another that hangs.
#[test]
fn a_model_is_found_and_told_of_with_no_word_from_the_server_of_another() {
    let rig = Rig::new("beside");
    let beside = StandIn::serving(|_| StandIn::answer("503 Service Unavailable", b"{}"));
    let other = rig.started_on(beside.address().rsplit(':').next().unwrap().parse().unwrap(), "c0a1b2c3d", "willow");
    let (cell, _port) = rig.started("c0a1b2c3e", "gemma");
    let copies = rig.models.copies("gemma");
    assert_eq!(copies.iter().map(|copy| (copy.id.as_str(), copy.state)).collect::<Vec<_>>(), [("c0a1b2c3e", "running")]);
    let alone = rig.models.model("gemma").unwrap();
    assert_eq!((&alone["id"], &alone["caravan"]["state"]), (&json!("gemma"), &json!("running")));
    assert_eq!(rig.models.model("no such model"), None);
    assert_eq!(beside.asked(), Vec::<String>::new(), "the other's server heard nothing of it");
    let list = rig.models.listing();
    assert_eq!(list.iter().find(|row| row["id"] == "gemma"), Some(&alone), "the list says the same of it");
    assert!(!beside.asked().is_empty(), "negative: the list says the places of every model, and asks each");
    for cell in [other, cell] {
        cell.process.stop();
    }
}

/// The reader's Important 1 on !1236, in the list: a server on its way out answers nobody, and the run ends while its figures are waited for. The
/// list said it runs and no word of a load: a lamp of a model that answers.
#[test]
fn a_copy_that_ends_while_the_list_is_made_is_not_said_to_run_without_its_load() {
    let rig = Rig::new("ends-meanwhile");
    let cells = Arc::clone(&rig.cells);
    let server = StandIn::serving(move |_| {
        drop(cells.table.at("c0a1b2c3d").process.stop());
        StandIn::answer("503 Service Unavailable", b"{}")
    });
    rig.started_on(server.address().rsplit(':').next().unwrap().parse().unwrap(), "c0a1b2c3d", "gemma");
    let looked = json!(["running", true, [["c0a1b2c3d", "running", true]]]);
    assert_eq!(rig.said("gemma"), looked, "as it was when it was looked at");
    let gone = json!(["stopped", null, [["c0a1b2c3d", "stopped", null]]]);
    assert_eq!(rig.said("gemma"), gone, "negative: it is gone, and loads nothing");
}

/// The run ended between the question whether it loads and the one whether it runs, which looks at the clock first. What does not run loads nothing.
#[test]
fn a_copy_gone_between_the_two_questions_says_no_load() {
    let clock = Arc::new(AtNextLook::default());
    let rig = Rig::by("gone-between", clock.clone());
    let (cell, _port) = rig.started("c0a1b2c3d", "gemma");
    clock.set(move || drop(cell.process.stop()));
    assert_eq!(rig.said("gemma"), json!(["stopped", null, [["c0a1b2c3d", "stopped", null]]]));
}

/// Issue #761: a start the machine turned away before its process left the cell no name of its own, and the list called its model
/// `cell-<id>`. The controller moved the pools' rows to that name, and two rows of two such models became one. Every way a start is turned
/// away, of both kinds: the list calls the model what the controller's settings call it, as before the start.
#[test]
fn a_start_the_machine_turns_away_leaves_the_model_its_name() {
    let tools = Arc::new(Tools::default());
    // Of the second card 1 607 MiB are free; of the machine's 60 GiB, 4.
    tools.used_mib.store(31_000, Ordering::SeqCst);
    let rig = Rig::with("turned-away", "http://127.0.0.1:9", tools, HandClock::at(1_000));
    std::fs::write(rig.folder.path.join("meminfo"), "MemTotal: 62914560 kB\nMemAvailable: 4194304 kB\n").unwrap();
    let holder = rig.cells.table.at("c0a1b2cff");
    rig.cells.table.hold(&holder, Some(23_989));
    let promise =
        |mib: i64, need: Value| json!({"ram": {"reserveMiB": mib, "who": "the engine", "why": "", "lower": "it", "need": need}});
    let need = json!({"weightsMiB": 1024, "kvMiB": 22528, "buffersMiB": 0, "draftMiB": 0, "totalMiB": 23552});
    let card = json!({"vram": {"device": "1", "reserveMiB": 20_000, "who": "the engine", "why": "", "lower": "it"}});
    let one_port = json!({"ports": {"base": 23_989, "upper": 23_989}});
    let ways = [
        ("c0a1b2c01", "command", card, "VRAM is free on GPU 1"),
        ("c0a1b2c02", "command", promise(30_720, Value::Null), "only 4.0 GiB is available"),
        ("c0a1b2c03", "command", promise(1_024, need.clone()), "this start is refused (issue #203)"),
        ("c0a1b2c04", "command", one_port.clone(), "no free port"),
        ("c0a1b2c05", "command", json!({"env": {"NOT A NAME": "x"}}), "env must map"),
        ("c0a1b2c06", "command", json!({"shellLine": ""}), "controller sent no shellLine"),
        ("c0a1b2c07", "llama", promise(30_720, Value::Null), "only 4.0 GiB is available"),
        ("c0a1b2c08", "llama", promise(1_024, need), "this start is refused (issue #203)"),
        ("c0a1b2c09", "llama", one_port, "no free port"),
        ("c0a1b2c0a", "llama", json!({"env": {"NOT A NAME": "x"}}), "env must map"),
        (
            "c0a1b2c0b",
            "llama",
            json!({"engineHome": "/no/such/engines/llama-server/v1"}),
            "is no version folder of llama-server's package",
        ),
    ];
    let models: Vec<String> = ways.iter().map(|(cell, ..)| format!("model of {cell}")).collect();
    let kept: Vec<(&str, &str)> = ways.iter().zip(&models).map(|((cell, ..), model)| (*cell, model.as_str())).collect();
    rig.keeps(&kept);
    let names = || rig.models.groups().into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    let before = names();
    assert_eq!(before, models, "each is a model of the machine before anything starts it");
    for ((cell, kind, carries, words), model) in ways.iter().zip(&models) {
        let said = match rig.asked(cell, kind, model, carries) {
            Ok(said) => said["error"].as_str().unwrap_or_else(|| panic!("{kind} {cell} is taken: {said}")).to_string(),
            Err(refused) => refused.message,
        };
        assert!(said.contains(words), "{kind} {cell} is turned away for what the test says: {said}");
        let (name, state) = rig.called(cell);
        assert_eq!(name, *model, "{kind}, {words}: it is {state}, and called what it was");
    }
    assert_eq!(names(), before, "the pools' rows have nothing to follow");
}

/// The other half: what runs or starts is called what it was started as, whatever the settings say since. Once it fell, its next start goes by
/// the settings, and the list by them too.
#[test]
fn a_model_keeps_the_name_of_its_run_and_takes_the_settings_name_once_the_run_is_over() {
    let (go, wait) = channel::<()>();
    let controller = StandIn::serving(move |_| {
        // The test lets the file go.
        wait.recv_timeout(Duration::from_secs(20)).unwrap_err();
        StandIn::answer("404 Not Found", b"nothing here")
    });
    let rig = Rig::with("name-of-the-run", controller.address(), Arc::new(NoTools), HandClock::at(1_000));
    let (starting, running) = ("c0a1b2c01", "c0a1b2c02");
    rig.keeps(&[(starting, "gemma"), (running, "willow")]);
    assert_eq!(rig.asked(starting, "llama", "gemma", &json!({})).unwrap()["ok"], true);
    let (cell, _port) = rig.started(running, "willow");
    rig.keeps(&[(starting, "gemma-long"), (running, "willow-long")]);
    assert_eq!(rig.called(starting), ("gemma".to_string(), "starting"), "its file still comes");
    assert_eq!(rig.called(running), ("willow".to_string(), "running"));
    drop(go);
    rig.failed(starting);
    Signals::kill(cell.process.running_pid().unwrap()).unwrap();
    rig.failed(running);
    assert_eq!(rig.called(starting).0, "gemma-long", "the start failed: the next one goes by the settings");
    assert_eq!(rig.called(running).0, "willow-long", "the run fell: so does its next one");
}

/// A run that ended while no scout watched it: the scout that finds it gone lets its record go, and with it the last word of its own on the name.
#[test]
fn a_model_whose_run_ended_unseen_keeps_its_name() {
    let rig = Rig::new("ended-unseen");
    let proc = rig.folder.path.join("proc");
    std::fs::create_dir_all(&proc).unwrap();
    std::fs::write(proc.join("stat"), "btime 500\n").unwrap();
    rig.keeps(&[("c0a1b2c01", "gemma")]);
    let gone = NewRecord { kind: "llama", pid: 4_194_000, name: "gemma".to_string(), ..NewRecord::default() };
    rig.cells.records.add("c0a1b2c01", gone);
    rig.cells.adopt_survivors();
    assert_eq!(rig.called("c0a1b2c01"), ("gemma".to_string(), "failed"));
}
