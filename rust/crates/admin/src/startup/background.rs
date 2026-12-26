//! What a start leaves running: the walks made once, each on a thread of its own, and the passes made again and again. A thread that does not
//! start says so, and the rest go on.

use super::Startup;
use crate::app::App;
use crate::fleet::{
    gpu_driver::DriverWatch, host_power::HostPower, on_demand::OnDemandGroups, on_demand::OnDemandSwitch,
    remote_cells::RemoteCells,
};
use crate::models::model_list::ModelList;
use crate::monitoring::MonitorSampler;
use crate::proxies::config::ProxiesConfig;
use crate::proxies::dsl::RouterDsl;
use crate::proxies::queue_thresholds::QueueThresholds;
use crate::store::admin::AdminStore;
use crate::topology::watch::BoardWatch;
use crate::topology::{RouterOutputs, TopologyState};
use plumbing::{Log, Ticking};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

impl Startup {
    /// The routes' fallback marks as the routes say them: written only when they moved — a change that changed nothing writes nothing.
    fn cloud_fallback(app: &App) {
        let marked = ProxiesConfig::of(app).change(|payload| {
            if let Some(routes) = payload.get_mut("routes").and_then(Value::as_array_mut) {
                RouterDsl::recompute_cloud_fallback(routes);
            }
            Ok(())
        });
        if let Err(error) = marked {
            Log::line(&format!("cloud: the fallback marks not saved ({})", error.message));
        }
    }

    fn thread(name: &str, work: impl FnOnce() + Send + 'static) {
        if let Err(error) = std::thread::Builder::new().name(name.to_string()).spawn(work) {
            Log::line(&format!("[{name}] not started: {error}"));
        }
    }

    pub(super) fn background(&self) {
        let shared = |work: fn(&App)| {
            let app = Arc::clone(&self.app);
            move || work(&app)
        };
        Self::thread("models-folder", shared(|app| drop(ModelList::of(app).rows())));
        // The routers' outputs saved in line with the stores at the start, as the first read of the board did until issue #85: a read
        // writes nothing now, it only shows them so (`RouterOutputs::shown`).
        RouterOutputs::follow_soon(&self.app);
        RouterOutputs::watch(&self.app);
        // The board's first read counts the clients' calls over the whole journal: seconds over a month of it. Here, not under the operator's first look after a new version.
        Self::thread("board-warm", shared(|app| drop(TopologyState::of(app).state(false))));
        Self::said_if_refused("monitor-sampler", MonitorSampler::start_thread(&self.app));
        // The machines' histories take their samples on a tick of their own (`history_tick`, 2 s), never on a read of the board: until
        // issue #85 (2026-11-14) every read of /api/topology took one, each open tab made them run faster, and a read changed what the
        // next read said.
        let app = Arc::clone(&self.app);
        let tick = Duration::from_secs_f64(self.app.paths.history_tick);
        Ticking::in_background("histories", tick, move || RemoteCells::of(&app).sample_reports());
        // While a board is watched its tick (`board_tick`, 5 s) pulls the scouts' state; watched or not, it brings the routers' outputs in line with
        // what changed: a read writes nothing (issue #85).
        let app = Arc::clone(&self.app);
        let tick = Duration::from_secs_f64(self.app.paths.board_tick);
        Ticking::in_background("board-watch", tick, move || BoardWatch::pass(&app));
        Self::thread("cloud-fallback", shared(Self::cloud_fallback));
        let app = Arc::clone(&self.app);
        Ticking::in_background("queue-thresholds", Duration::from_secs(QueueThresholds::REFRESH_SECONDS), move || {
            QueueThresholds::of(&app).compute();
        });
        Ticking::in_background("memory-back", Duration::from_secs(60), os::Allocator::give_back);
        // The admin document's writer: what changed in these seconds goes to the file in one write, and a pass that finds only the
        // machines' figures changed writes nothing (issue #105).
        let app = Arc::clone(&self.app);
        Ticking::in_background("admin-save", AdminStore::WRITE_EVERY, move || {
            app.admin.save_if_touched();
        });
        // A sign-in renewed while its file could not be written is written as soon as it can be.
        Ticking::in_background("sign-ins", files::CredentialVault::SAVE_EVERY, shared(|app| app.vault.save_unsaved()));
        Self::said_if_refused("gpu-driver-watch", DriverWatch::start_thread(&self.app));
        Self::said_if_refused("host-power-schedule", HostPower::start_thread(&self.app));
        crate::nominations::Judging::watch(&self.app);
        OnDemandSwitch::watch(&self.app);
        crate::fleet::engine_moves::EngineMoves::watch(&self.app);
        OnDemandGroups::watch_joins(&self.app);
    }

    fn said_if_refused(name: &str, started: std::io::Result<()>) {
        if let Err(error) = started {
            Log::line(&format!("[{name}] not started: {error}"));
        }
    }
}
