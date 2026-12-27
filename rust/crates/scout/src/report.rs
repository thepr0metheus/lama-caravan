//! What this scout says about its machine, in three shapes: `public()`, everything, for `/api/state`; `heartbeat()`, the body of a heartbeat: the same facts under the same names; `pairing()`, what the scout's page shows and the controller reads first when it adds the scout: open even behind a token. One set of names for all of them: the controller keeps whichever report arrived last, and a field only one of them carried was erased by the other every minute.

use crate::cells::Cells;
use crate::cells::autostart::Autostart;
use crate::cells::suspect::CrashSuspect;
use crate::config::ScoutConfig;
use crate::driver::DriverFacts;
use crate::engines::ForeignEngines;
use crate::entry::machine_models::MachineModels;
use crate::identity::HostIdentity;
use crate::machine::Machine;
use crate::own_release::OwnRelease;
use crate::runtimes::builds::LlamaBuilds;
use crate::runtimes::homes_before::StandingHomes;
use crate::runtimes::installs::EngineInstalls;
use crate::state::ScoutState;
use crate::telemetry::Telemetry;
use os::Host;
use os::clock::Clock;
use rules::{Coerce, ScoutTarget};
use serde_json::{Map, Value, json};
use std::sync::Arc;

/// What the report asks of the other parts.
pub struct Report {
    /// The settings.
    pub config: Arc<ScoutConfig>,
    /// The memory.
    pub state: Arc<ScoutState>,
    /// The machine.
    pub machine: Arc<Machine>,
    /// The cells.
    pub cells: Arc<Cells>,
    /// The builds.
    pub builds: Arc<LlamaBuilds>,
    /// Cached engine help, refreshed by a worker rather than by a report.
    pub build_flags: Arc<crate::runtimes::build_flags::BuildFlags>,
    /// The autostart.
    pub autostart: Arc<Autostart>,
    /// The suspect.
    pub suspect: Arc<CrashSuspect>,
    /// The telemetry.
    pub telemetry: Arc<Telemetry>,
    /// The name the board shows follows the machine's hostname.
    pub identity: Arc<HostIdentity>,
    /// Ollama, LM Studio on this machine: their last scan.
    pub engines: Arc<ForeignEngines>,
    /// The NVIDIA driver as the next boot will meet it.
    pub driver: Arc<DriverFacts>,
    /// The machine's models as its entry lists them.
    pub entry_models: Arc<MachineModels>,
    /// The engines installed from their packages.
    pub engine_installs: Arc<EngineInstalls>,
    /// The homes of before that still stand on the machine (#422).
    pub homes_before: Arc<StandingHomes>,
    /// The clocks.
    pub clock: Arc<dyn Clock>,
}

impl Report {
    /// The version this scout reports: the floor a controller checks what it can ask against. It stands still, a release is named by its commit.
    pub const VERSION: &'static str = "2.93.0";
    const DEFAULT_PORT: i64 = 8092;

    /// How hot each part of the machine is (2.68.0, #340): every sensor that reads, each part once; `[]` where none reads, and then
    /// `temperaturesUnread` says why in a word of `rules::TemperaturesUnread` (#371). A list that reads has no such field.
    fn put_temperatures(&self, out: &mut Map<String, Value>) {
        out.insert("temperatures".to_string(), self.machine.temperatures());
        if let Some(why) = self.machine.temperatures_unread() {
            out.insert("temperaturesUnread".to_string(), json!(why));
        }
    }

    /// The words Python's `sys.platform` says.
    fn platform() -> &'static str {
        match std::env::consts::OS {
            "macos" => "darwin",
            other => other,
        }
    }

    /// The cells' runs, and after them what the cards and the machine's memory have left: in this order, so that a run the report calls ready
    /// holds what the report says is taken (issue #751). One the report says loads may have got ready meanwhile, and is read by the next. Beside them
    /// how long the machine is up (2.93.0, #787): whatever was asked of it before is over, and a cell it names now came up by its saved settings.
    fn put_runs(cells: &Cells, out: &mut Map<String, Value>) {
        let mut views = cells.views();
        cells.say_own_memory(&mut views);
        let look = cells.machine.look();
        out.insert("gpus".to_string(), json!(look.cards));
        // Why `nvidia-smi` named no card, in its words: "" when it named them or is not installed.
        out.insert("gpuError".to_string(), json!(look.error));
        // When the cards were asked, by this machine's clock, as `ready.at` of a run is: the two say whether the run is in the cards' figures.
        out.insert("gpusReadAt".to_string(), json!(look.at as i64));
        // Of the same look, never of one asked for again: what is free and what is held are weighed together (issue #761).
        // absent-ok: a machine whose nvidia-smi did not answer has no process on its cards, as `Machine::compute_apps` says it.
        out.insert("computeApps".to_string(), json!(look.apps.unwrap_or_default()));
        out.insert("cpu".to_string(), cells.machine.cpu_ram());
        // The single-cell view older controllers read: the first cell's.
        let first = views.first().cloned();
        out.insert("llamaNode".to_string(), first.unwrap_or_else(|| json!({"running": false, "phase": "idle"})));
        out.insert("llamaNodes".to_string(), Value::Array(views));
        // No word where the system does not say when it booted.
        if let Some(booted) = cells.processes.booted_at() {
            out.insert("uptimeSec".to_string(), json!(cells.clock.epoch() as i64 - booted));
        }
    }

    fn cache(&self) -> Value {
        let mut cache = Value::Object(self.cells.cache_facts());
        self.machine.shelf_drives(&mut cache);
        cache
    }

    /// Everything this scout reports, for `/api/state`.
    pub fn public(&self) -> Map<String, Value> {
        let version = self.builds.binary_version();
        let mut out = Map::new();
        out.insert("service".to_string(), json!("caravan-scout"));
        out.insert(ScoutTarget::CHECKS.to_string(), json!(true));
        out.insert("scoutVersion".to_string(), json!(Self::VERSION));
        if let Some(release) = OwnRelease::running() {
            out.insert("scoutCommit".to_string(), json!(release.commit()));
            // The bundle it was built from, which the controller hands it the next one of: said with the release alone, as it matters only to a
            // scout that can replace itself.
            if let Some(platform) = OwnRelease::platform() {
                out.insert("scoutPlatform".to_string(), json!(platform.word()));
            }
        }
        out.insert("llamaBinaryVersion".to_string(), json!(version));
        out.insert("buildFlags".to_string(), self.build_flags.facts());
        out.insert("prismRuntime".to_string(), self.cells.prism.facts());
        out.insert("llamaBinaryMtime".to_string(), json!(self.builds.binary_mtime()));
        out.insert("llamaUpdate".to_string(), self.builds.status_slim());
        // The engines installed from their packages, each version with its folder, size and commit: `null` before the first look, which is
        // not knowing yet and no empty shelf. No install job beside it since 2.80.0 (#715), no trial of a version since 2.81.0 (#760): the
        // scout runs neither.
        out.insert("installedEngines".to_string(), self.engine_installs.installed());
        // The homes of before that still stand here (2.71.0, #422): `[{engine, path}]`, `[]` for none — what the owner looks at before a
        // start may no longer run on one (plan #383).
        out.insert("homesBefore".to_string(), self.homes_before.standing());
        // Cells crashing soon after a fresh `llama.cpp` build: the board's banner offers a rollback.
        out.insert("llamaSuspect".to_string(), self.suspect.verdict(Some(&version)));
        // That this machine is sampled second by second, and how: the controller asks `/api/telemetry` only of a scout that says so.
        out.insert("telemetry".to_string(), self.telemetry.describe());
        out.insert(
            "host".to_string(),
            json!({"id": self.config.get("hostId"), "name": self.identity.name(), "hostname": Host::name(), "ip": self.machine.address()}),
        );
        out.insert("controllerUrl".to_string(), self.config.get("controllerUrl").unwrap_or(Value::Null));
        Self::put_runs(&self.cells, &mut out);
        // Model engines on this machine that are not its cells: `null` before the first scan, `[]` when none were found.
        out.insert("engines".to_string(), self.engines.views());
        self.put_temperatures(&mut out);
        out.insert("platform".to_string(), json!(Self::platform()));
        // The NVIDIA driver as the next boot will meet it: `null` where there is no NVIDIA driver, or not Linux.
        out.insert("driver".to_string(), self.driver.facts());
        out.insert("heartbeat".to_string(), self.state.get("heartbeat").unwrap_or_else(|| json!({})));
        // The cells that start with the machine: which, with what, and which this boot did not start (`Autostart::facts`).
        out.extend(self.autostart.facts());
        // The machine's models as `GET /v1/models` lists them: a controller names a model of this machine by its name, as a client of the entry does.
        out.insert("entryModels".to_string(), json!(self.entry_models.listing()));
        // The model cache: how many of the last models it keeps, what it holds, what of that this scout did not download, what the disk has left.
        out.insert("modelCache".to_string(), self.cache());
        out.insert("time".to_string(), json!(self.clock.epoch() as i64));
        out
    }

    /// What the scout's page shows, and nothing more: open even when a fleet token closes the rest. The controller reads this first when it adds the scout: that a scout answers at the address, which version, whether it holds a token. No controller reply here, and nothing a caller could act on.
    pub fn pairing(&self) -> Value {
        let gpus: Vec<String> = self
            .machine
            .gpus()
            .iter()
            .map(|gpu| {
                let name = [gpu.get("name"), gpu.get("model")].into_iter().flatten().find(|word| Coerce::truthy(Some(*word)));
                name.map_or_else(|| "GPU".to_string(), |name| Coerce::text(Some(name)))
            })
            .collect();
        let nodes = self.cells.views();
        let running = nodes.iter().filter(|node| Coerce::truthy(node.get("running"))).count();
        let beat = self.state.get("heartbeat").filter(|beat| beat.is_object()).unwrap_or_else(|| json!({}));
        let shown: Map<String, Value> = ["state", "lastAt", "error"]
            .iter()
            .filter_map(|key| beat.get(*key).map(|value| ((*key).to_string(), value.clone())))
            .collect();
        let port = self
            .config
            .get("listenPort")
            .filter(|port| Coerce::truthy(Some(port)))
            .and_then(|port| Coerce::int(&port))
            .unwrap_or(Self::DEFAULT_PORT);
        json!({
            "service": "caravan-scout",
            "version": Self::VERSION,
            "hostId": self.config.get("hostId"),
            "hostname": Host::name(),
            "ip": self.machine.address(),
            // What the operator types on the controller: address and this port.
            "port": port,
            "platform": Self::platform(),
            "gpus": gpus,
            "cells": {"running": running, "total": nodes.len()},
            "controllerUrl": self.config.text("controllerUrl"),
            "tokenRequired": !self.config.token().is_empty(),
            "heartbeat": shown,
        })
    }

    /// The heartbeat's body: the same facts as `public()`, under the same names, minus what only the scout's own API needs.
    pub fn heartbeat(&self) -> Value {
        Self::heartbeat_body(&self.public(), &self.config.text("listenPort"))
    }

    /// The wire body from a snapshot, so the projection can be pinned without reading a machine.
    pub(crate) fn heartbeat_body(state: &Map<String, Value>, port: &str) -> Value {
        const KEPT: [&str; 33] = [
            ScoutTarget::CHECKS,
            "host",
            "gpus",
            "gpuError",
            "gpusReadAt",
            "computeApps",
            "engines",
            "cpu",
            "temperatures",
            "temperaturesUnread",
            "platform",
            "driver",
            "llamaNode",
            "llamaNodes",
            "uptimeSec",
            "llamaBinaryVersion",
            "llamaBinaryMtime",
            "llamaUpdate",
            "llamaSuspect",
            "installedEngines",
            "homesBefore",
            "telemetry",
            "scoutVersion",
            "scoutCommit",
            "scoutPlatform",
            "prismRuntime",
            "buildFlags",
            "autostart",
            "autostartRefused",
            "autostartRequests",
            "entryModels",
            "modelCache",
            "time",
        ];
        let mut out = Map::new();
        for key in KEPT {
            if let Some(value) = state.get(key) {
                out.insert(key.to_string(), value.clone());
            }
        }
        let ip = state.get("host").and_then(|host| host.get("ip")).map_or_else(String::new, |ip| Coerce::text(Some(ip)));
        out.insert("agentUrl".to_string(), json!(format!("http://{ip}:{port}")));
        Value::Object(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cells::ready::ReadyNote;
    use crate::cells::ready::tests::{CELL, ReadyRig};
    use std::sync::atomic::Ordering;

    #[test]
    fn the_heartbeat_carries_the_reason_beside_empty_temperatures() {
        let state = json!({"temperatures": [], "temperaturesUnread": "root-only"});
        let body = Report::heartbeat_body(state.as_object().unwrap(), "8092");
        assert_eq!(
            (body.get("temperatures"), body.get("temperaturesUnread")),
            (Some(&json!([])), Some(&json!("root-only"))),
            "the heartbeat body must carry the empty list and its reason together"
        );
    }

    /// Issue #751: a run that got ready while the report was made was called ready beside the memory of a moment before.
    #[test]
    fn a_run_the_report_calls_ready_was_ready_before_the_cards_were_asked() {
        let rig = ReadyRig::new("report");
        let pid = rig.started();
        let cell = rig.cells.table.at(CELL);
        let figures = rules::RunReady { at: 1_005, health_seconds: 5.0, vram_mib: None, ram_mib: None };
        let gets_ready = Arc::clone(&cell);
        *rig.tools.at_smi.lock().unwrap() = Some(Box::new(move |_, asked| {
            if asked == "cards" {
                gets_ready.facts().ready = Some(ReadyNote { pid, figures: figures.clone() });
            }
        }));
        let said = || {
            let mut out = Map::new();
            Report::put_runs(&rig.cells, &mut out);
            let run = out["llamaNodes"][0].clone();
            assert_eq!(out["llamaNode"], run, "the one view an older controller reads is the first of the same list");
            let body = Report::heartbeat_body(&out, "8092");
            (run.get("loading").cloned(), run["ready"]["at"].clone(), body["gpusReadAt"].clone())
        };
        rig.clock.pass(5);
        assert_eq!(said(), (Some(json!(true)), Value::Null, json!(1_005)), "it got ready while the cards were asked");
        rig.clock.pass(1);
        assert_eq!(
            said(),
            (None, json!(1_005), json!(1_006)),
            "the next report asks the cards again: they were asked while it loaded"
        );
        rig.clock.pass(3);
        assert_eq!(said(), (None, json!(1_005), json!(1_009)), "the first look after it got ready is kept two seconds");
        rig.clock.pass(4);
        assert_eq!(
            said(),
            (None, json!(1_005), json!(1_009)),
            "negative: a look kept says when it was taken, not when it was read"
        );
        rig.stop();
    }

    /// Issue #787: a start asked of a machine that rebooted since is over, and its saved settings bring the cell up under the same name. Nothing else in the
    /// report tells the one from the other.
    #[test]
    fn the_report_says_how_long_the_machine_is_up() {
        let rig = ReadyRig::new("report-uptime");
        let said = || {
            let mut out = Map::new();
            Report::put_runs(&rig.cells, &mut out);
            Report::heartbeat_body(&out, "8092").get("uptimeSec").cloned()
        };
        assert_eq!(said(), None, "a system that does not say when it booted: no word, and no zero");
        let stat = rig.folder.path.join("proc/stat");
        std::fs::create_dir_all(stat.parent().unwrap()).unwrap();
        std::fs::write(&stat, "cpu  1 2 3\nbtime 400\nprocesses 7\n").unwrap();
        assert_eq!(said(), Some(json!(600)));
        rig.clock.pass(5);
        assert_eq!(said(), Some(json!(605)));
        std::fs::write(&stat, "cpu  1 2 3\nbtime 1003\nprocesses 1\n").unwrap();
        assert_eq!(said(), Some(json!(2)), "it booted again");
        rig.stop();
    }

    /// The run's card as the controller gets it: what the report says is free of it, and what it says the processes on it hold.
    fn card_of(rig: &ReadyRig) -> (i64, i64) {
        let mut out = Map::new();
        Report::put_runs(&rig.cells, &mut out);
        let body = Report::heartbeat_body(&out, "8092");
        let free = body["gpus"][1]["memoryFreeMiB"].as_str().unwrap().parse().unwrap();
        let on_it = body["computeApps"].as_array().unwrap().iter().filter(|app| app["gpuUuid"] == "GPU-b");
        (free, on_it.map(|app| app["usedMiB"].as_i64().unwrap()).sum())
    }

    /// Issue #761: the cards were read anew every 10 s and their processes every 5 s. A model that grew between the two was said to hold more already,
    /// while its card was said to have as much free as before. The group took the difference for room, and the second model fell for want of it.
    #[test]
    fn what_a_card_has_free_and_what_is_held_of_it_are_of_one_moment() {
        const CARD: i64 = 32_607;
        let mut apart = Vec::new();
        for grows_after in [1, 4, 6, 9] {
            let rig = ReadyRig::new(&format!("one-look-{grows_after}"));
            rig.tools.used_mib.store(16_152, Ordering::SeqCst);
            rig.started();
            // The first look after a run came is kept two seconds, the next one for its whole time.
            card_of(&rig);
            rig.clock.pass(2);
            assert_eq!(card_of(&rig), (16_455, 16_152));
            rig.clock.pass(grows_after);
            rig.tools.used_mib.store(16_882, Ordering::SeqCst);
            for second in grows_after..grows_after + 12 {
                let (free, held) = card_of(&rig);
                if free + held != CARD {
                    apart.push((grows_after, second, free + held - CARD));
                }
                rig.clock.pass(1);
            }
            assert_eq!(card_of(&rig), (15_725, 16_882), "what it took is seen");
            rig.stop();
        }
        assert!(apart.is_empty(), "(grew after s, reported after s, MiB said past the card's own): {apart:?}");
    }

    /// The same memory taken while the look is made. Between the two questions it is gone from the card and nobody is said to hold it: the next model
    /// waits for the next report. Asked the other way round, it was promised to that model. And the report takes both from the one look it made: a
    /// second one, asked for as the run got ready meanwhile, would stand beside figures of before.
    #[test]
    fn memory_taken_while_the_cards_are_asked_is_never_said_to_be_free_and_held() {
        for (at, said) in [("apps", (15_725, 16_882)), ("cards", (15_725, 16_152)), ("links", (16_455, 16_152))] {
            let rig = ReadyRig::new(&format!("grows-at-{at}"));
            rig.tools.used_mib.store(16_152, Ordering::SeqCst);
            let pid = rig.started();
            let cell = rig.cells.table.at(CELL);
            *rig.tools.at_smi.lock().unwrap() = Some(Box::new(move |tools, asked| {
                if asked == at {
                    tools.used_mib.store(16_882, Ordering::SeqCst);
                    let figures = rules::RunReady { at: 1_000, health_seconds: 5.0, vram_mib: None, ram_mib: None };
                    cell.facts().ready = Some(ReadyNote { pid, figures });
                }
            }));
            assert_eq!(card_of(&rig), said, "taken as the {at} are asked");
            assert_eq!(card_of(&rig), (15_725, 16_882), "the next report says it whole");
            rig.stop();
        }
    }

    /// Issue #772 (Н092): memory given back while the look is made was said free of the card and held by its process at once, and a second model was put into
    /// room counted twice.
    #[test]
    fn memory_given_back_while_the_cards_are_asked_is_never_said_to_be_free_and_held() {
        for (at, said) in [("apps", (25_607, 7_000)), ("cards", (16_455, 16_152)), ("links", (16_455, 16_152))] {
            let rig = ReadyRig::new(&format!("gives-back-at-{at}"));
            rig.tools.used_mib.store(16_152, Ordering::SeqCst);
            rig.started();
            *rig.tools.at_smi.lock().unwrap() = Some(Box::new(move |tools, asked| {
                if asked == at {
                    tools.used_mib.store(7_000, Ordering::SeqCst);
                }
            }));
            assert_eq!(card_of(&rig), said, "given back as the {at} are asked");
            assert_eq!(
                rig.cells.machine.gpus()[0]["memoryFreeMiB"],
                "24276",
                "at {at}: negative: the other card's figures are its own"
            );
            rig.clock.pass(5);
            assert_eq!(card_of(&rig), (25_607, 7_000), "at {at}: the next look says it whole");
            rig.stop();
        }
    }

    /// `nvidia-smi` answers one of the two questions and not the other: what it answered stays, and the other is said as ever. The cards say why, in its
    /// words; of the processes the report has none, and the watch over the peaks hears that nobody read them (#712).
    #[test]
    fn a_question_nvidia_smi_does_not_answer_takes_nothing_from_the_other() {
        let rig = ReadyRig::new("half-a-look");
        rig.tools.used_mib.store(16_152, Ordering::SeqCst);
        rig.started();
        let said = |unanswered: &'static str| {
            *rig.tools.unanswered.lock().unwrap() = vec![unanswered];
            rig.clock.pass(5);
            let mut out = Map::new();
            Report::put_runs(&rig.cells, &mut out);
            let listed = out["computeApps"].as_array().unwrap().len();
            let read = rig.cells.machine.compute_apps_read().map(|apps| apps.len());
            (out["gpus"][1]["memoryFreeMiB"].clone(), out["gpuError"].clone(), listed, read)
        };
        assert_eq!(said("links"), (json!("16455"), json!(""), 2, Some(2)));
        assert_eq!(said("apps"), (json!("16455"), json!(""), 0, None), "the cards stay");
        assert_eq!(said("cards"), (Value::Null, json!("nvidia-smi did not answer in 5 s"), 2, Some(2)), "the processes stay");
        rig.stop();
    }

    /// Issue #761: the report says of each run what its processes hold of the machine's memory for themselves, its own process and the ones it started; `null`
    /// where the kernel does not say it. A cell that does not run has no word of it, and a view asked each second of a start is not read for it.
    #[test]
    fn a_run_in_the_report_says_the_memory_that_is_its_own() {
        let rig = ReadyRig::new("report-own-memory");
        let pid = rig.started();
        let said = || {
            let mut out = Map::new();
            Report::put_runs(&rig.cells, &mut out);
            Report::heartbeat_body(&out, "8092")["llamaNodes"][0].clone()
        };
        assert_eq!(said().get("ownRamBytes"), Some(&Value::Null), "no `/proc` says it here");
        let proc_root = rig.folder.path.join("proc");
        let holds = |pid: i64, mib: i64| {
            let at = proc_root.join(pid.to_string());
            std::fs::create_dir_all(at.join("task/1")).unwrap();
            let own = format!("Pss_Anon: {} kB\nPss_File: 20971520 kB\nPss_Shmem: 1024 kB\nLocked: 0 kB\n", mib * 1024);
            std::fs::write(at.join("smaps_rollup"), own).unwrap();
        };
        holds(pid, 1_024);
        assert_eq!(said()["ownRamBytes"], json!(1_024_i64 << 20), "20 GiB of the model's file are not its own");
        holds(990_001, 512);
        std::fs::write(proc_root.join(pid.to_string()).join("task/1/children"), "990001").unwrap();
        assert_eq!(said()["ownRamBytes"], json!(1_536_i64 << 20), "with the process it started");
        assert_eq!(rig.view().get("ownRamBytes"), None, "negative: a view alone is not weighed");
        rig.stop();
        assert_eq!(said().get("ownRamBytes"), None, "negative: what does not run holds nothing to say");
    }

    /// #715, #760: a scout of 2.81.0 installs no version and tries none, so its report says the versions it found (`installedEngines`)
    /// and neither job: whatever a state of before held, the heartbeat carries none.
    #[test]
    fn the_heartbeat_says_the_versions_and_no_install_or_trial_of_one() {
        let state = json!({"installedEngines": [], "engineTrial": {"running": false}, "engineInstall": {"running": false}});
        let body = Report::heartbeat_body(state.as_object().unwrap(), "8092");
        assert_eq!(body.get("installedEngines"), Some(&json!([])));
        assert!(body.get("engineInstall").is_none() && body.get("engineTrial").is_none(), "neither job: {body}");
        assert_eq!(
            Report::VERSION,
            "2.93.0",
            "the scout that says how long its machine is up, says within a second that nothing starts any more, checks model parts against known folder sizes, can disconnect engine output for a model check, and keeps loading state and the health path across a restart"
        );
    }
}
