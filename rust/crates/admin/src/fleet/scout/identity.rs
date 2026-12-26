//! A machine answers for itself, both through the cell door and at the scout's own paths.
use super::ScoutCall;
use crate::app::App;
use crate::domain::client::FleetClient;
use crate::domain::host::HostRecord;
use plumbing::http_client::HttpError;
use plumbing::log::Log;
use rules::{AppError, ScoutTarget};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// A repeated tick of a schedule or a group should not fill the journal with the same warning.
#[derive(Default)]
pub struct ScoutWarnings(Mutex<HashMap<String, String>>);

impl ScoutWarnings {
    pub(super) fn changed(&self, host: &str, other: &str) -> bool {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seen.insert(host.to_string(), other.to_string()).as_deref() != Some(other)
    }

    pub(super) fn clear(&self, host: &str) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(host);
    }
}

impl ScoutCall<'_> {
    pub(super) const OTHER: &'static str = "driverOtherMachine";

    /// Compare only the report id, never the displayed name, hostname or address.
    pub(super) fn answers(&self, said: Result<String, AppError>) -> Result<(), AppError> {
        Self::check_id(self.app, self.host_id(), said)
    }

    fn check_id(app: &App, host: &str, said: Result<String, AppError>) -> Result<(), AppError> {
        let other = said.map_err(|why| Self::silent(app, host, &why.message))?;
        if other == host {
            app.scout_warnings.clear(host);
            return Ok(());
        }
        let [name, actual] = app.admin.read(|doc| [host, &other].map(|id| HostRecord::shown_name(doc, id)));
        let words = format!("{name}: another machine answers at its address: {actual}");
        if app.scout_warnings.changed(host, &other) {
            Log::line(&format!("[scout] {words}"));
        }
        Err(AppError::with_status(words, 502).said(Self::OTHER, [("host", name), ("other", actual)]))
    }

    /// Only this status together with the answering scout's id is an address refusal.
    pub(super) fn refusal(&self, failure: &HttpError) -> Option<AppError> {
        let HttpError::Status(ScoutTarget::WRONG, body) = failure else { return None };
        Self::address_refusal(self.app, self.host_id(), ScoutTarget::WRONG, body.as_bytes())
    }

    pub(in crate::fleet) fn address_refusal(app: &App, host: &str, status: u16, body: &[u8]) -> Option<AppError> {
        if status != ScoutTarget::WRONG {
            return None;
        }
        let said: Value = serde_json::from_slice(body).ok()?;
        let id = said.get(ScoutTarget::ACTUAL).filter(|id| id.is_string())?;
        Self::check_id(app, host, FleetClient::validate_id(Some(id))).err()
    }
}
