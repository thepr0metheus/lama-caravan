//! The release the controller runs, watched. `CARAVAN_ROOT` is a link to one release: when it comes to name another, the controller takes
//! it. A release whose controller can be handed this one's sockets starts in this process's place (crate::hand_over): nothing is refused
//! meanwhile and the container does not restart. Any other release, one of before 2026-11-08, is started the old way: this process ends
//! once no request runs, or after `ReleasePatience` at the most (a machine's scout waits as long), and the container's restart starts it.
//! A new version so needs no password.

use crate::app::App;
use crate::hand_over::InPlace;
use crate::leaving::Leaving;
use crate::proxies::service::Services;
use crate::proxies::stats::ProxyStats;
use plumbing::{Log, Ticking};
use rules::{Coerce, ReleasePatience};
use serde_json::Value;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// The watch of one controller's release.
pub struct ReleaseWatch {
    app: Arc<App>,
    link: PathBuf,
    /// The release this process runs, as the link named it at the start.
    running: PathBuf,
    /// The board's socket, handed to a release started in this process's place.
    board: Option<TcpListener>,
    /// The release the link named at the last look, and its program when that one can be handed this one's sockets: a program's file is
    /// ten megabytes, read once a release.
    looked: Option<(PathBuf, Option<PathBuf>)>,
    /// When a release that is started the old way was first seen.
    waited_since: Option<f64>,
}

impl ReleaseWatch {
    /// How often the link is looked at.
    const LOOK: Duration = Duration::from_secs(5);

    /// Starts the watch, when `CARAVAN_ROOT` is a link. `board` is the board's socket.
    pub fn start(app: &Arc<App>, board: Option<TcpListener>) {
        let Some(link) = app.env.get("CARAVAN_ROOT").map(PathBuf::from).filter(|link| link.is_symlink()) else {
            return;
        };
        let Ok(running) = std::fs::canonicalize(&link) else {
            return;
        };
        let mut watch = Self { app: Arc::clone(app), link, running, board, looked: None, waited_since: None };
        Ticking::in_background("release-watch", Self::LOOK, move || watch.look());
    }

    fn look(&mut self) {
        let Ok(named) = std::fs::canonicalize(&self.link) else {
            return;
        };
        if named == self.running {
            return;
        }
        if self.looked.as_ref().is_none_or(|(looked, _)| *looked != named) {
            self.looked = Some((named, InPlace::program().filter(|program| InPlace::takes(program))));
        }
        if let Some((_, Some(program))) = &self.looked {
            Log::line(&format!(
                "a new release is in place ({}): this process starts it in its own place, handed the entry's and the board's sockets open",
                self.link.display()
            ));
            Leaving::of(&self.app).save();
            let error = InPlace::restart(&self.app, program, self.board.as_ref());
            Log::line(&format!(
                "the new release could not start in this process's place ({error}): this process ends and the container's restart starts it"
            ));
            std::process::exit(0);
        }
        let now = self.app.now();
        let since = *self.waited_since.get_or_insert(now);
        if Self::requests_running(&self.app) && now - since < ReleasePatience::SECONDS {
            return;
        }
        Log::line(&format!(
            "a new release is in place ({}), one that cannot be handed this one's sockets: this process ends and the container's restart starts it",
            self.link.display()
        ));
        Leaving::of(&self.app).save();
        std::process::exit(0);
    }

    /// Whether a request still runs, for a release started the old way. The proxy a new file replaced counts by itself: it answers what it
    /// holds, and the state file is the new one's by then, and says nothing of those. Ending here would cut them: the container's restart
    /// takes every process in it.
    fn requests_running(app: &App) -> bool {
        if Services::of(app).proxy_finishing() {
            return true;
        }
        let state = ProxyStats::of(app).sample();
        let agents = state.get("agents").and_then(Value::as_object).into_iter().flatten();
        agents.into_iter().any(|(_, row)| Coerce::truthy(row.get("active")))
    }
}
