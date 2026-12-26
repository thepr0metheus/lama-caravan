//! A machine this controller does not hear (issue #761). One rule says it: its last report is older than a report speaks
//! (`CARAVAN_HOST_REPORT_TTL`, three minutes); of a machine not heard since this controller started, as long has passed since the start. Until then
//! its first report may be on its way, and a controller started again refuses nobody. The mark of each model of its groups goes by it (`marks.rs`),
//! which refuses a request at once, and so does who takes a pool's next request (`cloud/next_row.rs`).

use crate::app::App;
use crate::domain::host::HostRecord;
use crate::store::base::Document;
use crate::store::topology::Topology;
use serde_json::{Value, json};

/// A silent machine, as its groups see it.
#[derive(Debug, Clone, PartialEq)]
pub struct Silence {
    /// What the board calls it.
    pub(super) machine: String,
    /// Since when it is silent (`Silence::since`).
    pub(super) began: f64,
}

impl Silence {
    /// Since when a machine last heard at `reported_at` is silent at `now`: its last report, or the start of this controller, which has not heard
    /// it yet. None while that report still speaks, or the first may be on its way.
    pub fn since(app: &App, reported_at: Option<f64>, now: f64) -> Option<f64> {
        let heard = reported_at.unwrap_or_else(|| app.services.since());
        (now - heard > app.paths.host_report_ttl as f64).then_some(heard)
    }

    /// The silence of the machine `host` of `doc` at `now`; none while it is heard.
    pub(super) fn of_host(app: &App, doc: &Document, host: &str, now: f64) -> Option<Self> {
        let reported_at = Topology::hosts_in(doc).and_then(|hosts| hosts.get(host)?.get("lastSeen")).and_then(Value::as_f64);
        Self::since(app, reported_at, now).map(|began| Self { machine: HostRecord::shown_name(doc, host), began })
    }

    /// Whether the machine `host` of `doc` is silent now.
    pub(crate) fn holds(app: &App, doc: &Document, host: &str) -> bool {
        Self::of_host(app, doc, host, app.now()).is_some()
    }

    /// What a request to any model of its groups hears. No time is said: words that move with the clock would write the proxy's settings every
    /// second.
    pub(super) fn words(&self) -> String {
        Self::words_for(&self.machine)
    }

    /// Also used by requests already queued for a restarting build without a group.
    pub(crate) fn words_for(machine: &str) -> String {
        format!("the machine {machine} does not report: its models take no requests until it does")
    }

    /// The same in the group's list (`waits`): the page says it in its own language, and counts how long.
    pub(super) fn json(&self) -> Value {
        json!({"reason": "silent", "machine": self.machine, "since": self.began})
    }
}
