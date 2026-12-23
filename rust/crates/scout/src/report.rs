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
use rules::Coerce;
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
    /// Their trials (#223): the last one's verdict rides every report.
    pub engine_trials: Arc<crate::runtimes::trials::EngineTrials>,
    /// The homes of before that still stand on the machine (#422).
    pub homes_before: Arc<StandingHomes>,
    /// The clocks.
    pub clock: Arc<dyn Clock>,
}

impl Report {
    /// The version this scout reports: the floor a controller checks what it can ask against. It stands still, a release is named by its commit.
    pub const VERSION: &'static str = "2.80.0";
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
    /// holds what the report says is taken (issue #751). One the report says loads may have got ready meanwhile, and is read by the next.
    fn put_runs(cells: &Cells, out: &mut Map<String, Value>) {
        let views = cells.views();
        let look = cells.machine.look();
        out.insert("gpus".to_string(), json!(look.cards));
        // Why `nvidia-smi` named no card, in its words: "" when it named them or is not installed.
        out.insert("gpuError".to_string(), json!(look.error));
        // When the cards were asked, by this machine's clock, as `ready.at` of a run is: the two say whether the run is in the cards' figures.
        out.insert("gpusReadAt".to_string(), json!(look.at as i64));
        out.insert("computeApps".to_string(), json!(cells.machine.compute_apps()));
        out.insert("cpu".to_string(), cells.machine.cpu_ram());
        // The single-cell view older controllers read: the first cell's.
        let first = views.first().cloned();
        out.insert("llamaNode".to_string(), first.unwrap_or_else(|| json!({"running": false, "phase": "idle"})));
        out.insert("llamaNodes".to_string(), Value::Array(views));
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
        // not knowing yet and no empty shelf. No install job beside it since 2.80.0: the scout installs nothing (#715).
        out.insert("installedEngines".to_string(), self.engine_installs.installed());
        // The trial it runs or ran last (#223), its verdict once it ended: the controller keeps the verdict from the report, whether or not
        // a page watched the trial.
        out.insert("engineTrial".to_string(), self.engine_trials.status_slim());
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
        const KEPT: [&str; 32] = [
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
            "llamaBinaryVersion",
            "llamaBinaryMtime",
            "llamaUpdate",
            "llamaSuspect",
            "installedEngines",
            "engineTrial",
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
        *rig.tools.at_cards.lock().unwrap() = Some(Box::new(move || {
            gets_ready.facts().ready = Some(ReadyNote { pid, figures: figures.clone() });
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
        rig.clock.pass(9);
        assert_eq!(
            said(),
            (None, json!(1_005), json!(1_009)),
            "negative: a look kept says when it was taken, not when it was read"
        );
        rig.stop();
    }

    /// #715: a scout of 2.80.0 runs no install, so its report says the versions it found (`installedEngines`) and its trial
    /// (`engineTrial`), and no install job: whatever a state of before held, the heartbeat carries none.
    #[test]
    fn the_heartbeat_says_the_versions_and_the_trial_and_no_install_job() {
        let state = json!({"installedEngines": [], "engineTrial": {"running": false}, "engineInstall": {"running": false}});
        let body = Report::heartbeat_body(state.as_object().unwrap(), "8092");
        assert_eq!((body.get("installedEngines"), body.get("engineTrial")), (Some(&json!([])), Some(&json!({"running": false}))));
        assert!(body.get("engineInstall").is_none(), "no install job: {body}");
        assert_eq!(Report::VERSION, "2.80.0", "the scout that installs nothing");
    }
}
