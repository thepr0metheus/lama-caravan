//! The model of a deleted build (#772). The record goes first, whatever the machine says: a machine that never answers would keep it for good, and
//! while it stands a start of it is let through. So the model may outlive its record: the machine was silent, or a start was on its way. No page can
//! stop a model of no record, so the controller sees to it: it asks for the stop as the record goes, and again for as long as the machine's reports
//! name the build running.

use super::scout::ScoutCall;
use super::server_cells::AssemblyRuns;
use super::start::ScoutStart;
use crate::app::App;
use crate::domain::host::HostRecord;
use crate::store::base::Document;
use crate::store::topology::Topology;
use plumbing::log::Log;
use rules::{AppError, Coerce};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};

/// When each machine was last asked to stop each deleted build it names running, on the monotonic clock. In memory: a controller that starts asks
/// anew.
#[derive(Default)]
pub struct DeletedRuns {
    asked: Mutex<HashMap<String, HashMap<String, f64>>>,
}

impl DeletedRuns {
    /// How long a machine is left to end a build before it is asked again, seconds: longer than one stop is waited for (`ScoutStart::stop_heard`).
    const AGAIN_SEC: f64 = 60.0;

    /// Asks machine `host_id` to stop build `id`, whose record is gone. `{ok: true}` once it says that nothing of the build runs there; else why
    /// nobody knows that, in the words of a page.
    pub fn stop(app: &App, host_id: &str, id: &str) -> Value {
        let (key, why) = match ScoutStart::of(app).stop_heard(&json!({"hostId": host_id, "cellId": id})) {
            Ok(said) if Coerce::truthy(said.get("ok")) => return json!({"ok": true}),
            Ok(said) => ("cellDeletedRefused", Coerce::text(said.pointer("/result/error"))),
            Err(unmet) if unmet.refusal.status == 404 => ("cellDeletedOffBoard", unmet.refusal.message),
            // Another machine at its address: this one said nothing.
            Err(unmet) if unmet.silent || ScoutCall::wrong_machine(&unmet.refusal) => {
                ("cellDeletedSilent", unmet.refusal.message)
            }
            Err(unmet) => ("cellDeletedRefused", unmet.refusal.message),
        };
        let name = app.admin.read(|doc| HostRecord::shown_name(doc, host_id));
        let words = format!("{id} is deleted, and its model may still run on {name}: {why}");
        ScoutCall::failed(json!({}), &AppError::with_status(words, 502).said(key, [("name", name)]))
    }

    /// Which of `running`, the deleted builds a report of `host_id` names running, it is asked to stop now: each it was not asked about within
    /// AGAIN_SEC. One it no longer names is forgotten, and is asked about at once if it runs again.
    fn due(&self, host_id: &str, running: Vec<String>, now: f64) -> Vec<String> {
        let mut machines = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        // absent-ok: a machine asked for nothing yet.
        let mut asked = machines.remove(host_id).unwrap_or_default();
        asked.retain(|id, at| running.contains(id) && now - *at < Self::AGAIN_SEC);
        let due: Vec<String> = running.into_iter().filter(|id| !asked.contains_key(id)).collect();
        asked.extend(due.iter().map(|id| (id.clone(), now)));
        if !asked.is_empty() {
            machines.insert(host_id.to_string(), asked);
        }
        due
    }

    /// After a report of `host_id` was kept: has the deleted builds it names running stopped. Only a build deleted here that has no record is one: a
    /// build brought back from a file of settings has its record again, and one that nobody deleted here is somebody else's. Quick: a stop waits up
    /// to forty seconds, on a thread of its own.
    pub fn heard(app: &App, host_id: &str, report: &Value) {
        let up = AssemblyRuns::nodes(report).into_iter().filter(|(_, node)| AssemblyRuns::up(node)).map(|(id, _)| id);
        let running = app.admin.read(|doc| up.filter(|id| Topology::deleted_and_gone(doc, id)).collect());
        for id in app.deleted_runs.due(host_id, running, app.clock.monotonic()) {
            Log::line(&format!("[cells] {host_id} runs {id}, which is deleted: it is asked to stop it"));
            let Some(app) = app.shared() else { return };
            let host = host_id.to_string();
            let asked = std::thread::Builder::new().name("deleted-run".to_string()).spawn(move || {
                if let Some(why) = Self::stop(&app, &host, &id).get("error") {
                    Log::line(&format!("[cells] {}", Coerce::text(Some(why))));
                }
            });
            if let Err(error) = asked {
                Log::line(&format!("[cells] {host_id}: no thread for the stop, a later report asks again: {error}"));
            }
        }
    }

    /// The deleted builds the board has no row of, each by the machine that names it and by its cell: those that this machine does not name with a run now. A
    /// silent machine named one in a report older than the deletion, and may stay silent for good; a heard one may go on naming a start that failed. What a
    /// heard machine does run holds its cards, and is shown until it is stopped, whatever another machine says of the same cell (#787).
    pub fn without_a_row(app: &App, doc: &Document) -> BTreeSet<(String, String)> {
        // absent-ok: a caravan of no machine has no build that one names.
        let machines = Topology::hosts_in(doc).into_iter().flatten();
        let named = machines.flat_map(|(name, host)| {
            let heard = Self::is_heard(app, host);
            let idle = AssemblyRuns::nodes(host).into_iter().filter(move |(_, node)| !(heard && AssemblyRuns::up(node)));
            idle.map(move |(id, _)| (name.clone(), id))
        });
        named.filter(|(_, id)| Topology::deleted_and_gone(doc, id)).collect()
    }

    /// Whether what the last report of machine `host` says of build `id` counts no more: the build is deleted, and the machine is silent. Switched off for
    /// good, it would hold the file of the build's model for ever.
    pub(crate) fn is_past(app: &App, doc: &Document, host: &Value, id: &str) -> bool {
        !Self::is_heard(app, host) && Topology::deleted_and_gone(doc, id)
    }

    fn is_heard(app: &App, host: &Value) -> bool {
        HostRecord::liveness(host, app.now_whole(), app.paths.host_report_ttl).0 == "online"
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
