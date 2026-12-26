//! Talking to caravan-scout on a client machine. A failure is said in words a person reads on the board, naming the machine.

use crate::app::App;
use crate::domain::client::FleetClient;
use crate::domain::host::HostRecord;
use crate::store::topology::Topology;
use plumbing::http_client::HttpError;
use plumbing::log::Log;
use rules::{AppError, Coerce, GroupCopies, PythonJson, ScoutTarget};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use wire::Percent;

mod unmet;
pub use unmet::Unmet;

/// The fleet token's field: a scout that holds a token asks for it.
pub struct ScoutAuth;

impl ScoutAuth {
    /// The field for controller→scout calls; none while accounts are off.
    pub fn fields(app: &App) -> Vec<(&'static str, String)> {
        if !app.auth.enabled().unwrap_or(false) {
            return Vec::new();
        }
        match app.auth.fleet_token() {
            Ok(token) if !token.is_empty() => vec![("X-Caravan-Token", token)],
            _ => Vec::new(),
        }
    }
}

/// The refusal of a start its machine makes already, or runs already: it says `underWay` beside its English words (issue #755). To whoever wanted
/// the cell up it is no failure.
pub struct UnderWay;

impl UnderWay {
    const STARTS: &'static str = "cellStartUnderWay";
    const RUNS: &'static str = "cellStartRunsAlready";

    /// The key a page says it by. `None` of any other refusal, and of a scout of before, which has no such field.
    fn key(failure: &HttpError) -> Option<&'static str> {
        let HttpError::Status(_, said) = failure else {
            return None;
        };
        let said: Value =
            serde_json::from_str(said).ok().filter(|said: &Value| said.get("underWay") == Some(&Value::Bool(true)))?;
        Some(if said.get("phase").and_then(Value::as_str) == Some("running") { Self::RUNS } else { Self::STARTS })
    }

    /// Whether `refusal` is one.
    pub fn is(refusal: &AppError) -> bool {
        refusal.said.as_ref().is_some_and(|said| [Self::STARTS, Self::RUNS].contains(&said.key))
    }
}

/// A repeated tick of a schedule or a group should not fill the journal with the same warning.
#[derive(Default)]
pub struct ScoutWarnings(Mutex<HashMap<String, String>>);

impl ScoutWarnings {
    fn changed(&self, host: &str, other: &str) -> bool {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seen.insert(host.to_string(), other.to_string()).as_deref() != Some(other)
    }

    fn clear(&self, host: &str) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(host);
    }
}

/// The scout of one machine.
pub struct ScoutCall<'app> {
    app: &'app App,
    host_id: String,
    agent_url: String,
    checks: bool,
}

impl<'app> ScoutCall<'app> {
    /// The scout of a machine that reported, at the address it reported.
    pub fn of_host(app: &'app App, host_id: &str) -> Result<Self, AppError> {
        let host_id = Coerce::strip(host_id).to_string();
        if host_id.is_empty() {
            return Err(AppError::new("hostId is required"));
        }
        let host = app.admin.change(|doc| Topology::of(doc).hosts().get(&host_id).cloned());
        let host = host
            .filter(|host| Coerce::truthy(Some(host)))
            .ok_or_else(|| AppError::with_status(format!("no scout has reported for host {host_id}"), 404))?;
        Self::at(app, host_id, &host)
    }

    /// Use the address and the capability from the same record, even if a report comes in meanwhile.
    pub(super) fn at(app: &'app App, host_id: String, host: &Value) -> Result<Self, AppError> {
        let checks = host.get(ScoutTarget::CHECKS) == Some(&Value::Bool(true));
        let agent_url = Coerce::text(host.get("agentUrl")).trim_end_matches('/').to_string();
        if agent_url.is_empty() {
            return Err(AppError::new(format!("host {host_id} reported no scout address")));
        }
        Ok(Self { app, host_id, agent_url, checks })
    }

    /// The scout's own words from an error's body; else the body; else the status.
    fn reason(failure: &HttpError) -> String {
        if let HttpError::Status(_, said) = failure {
            let parsed: Option<Value> = serde_json::from_str(said).ok();
            let words = parsed.as_ref().and_then(|parsed| parsed.get("error")).filter(|words| Coerce::truthy(Some(*words)));
            return match words {
                Some(words) => Coerce::str_of(Some(words)),
                None if !said.is_empty() => said.clone(),
                None => failure.to_string(),
            };
        }
        failure.to_string()
    }

    fn words_of(&self, failure: &HttpError) -> String {
        match failure {
            HttpError::Status(..) => format!("{}: {}", self.host_id, Self::reason(failure)).trim().to_string(),
            HttpError::Io(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                format!("{} answered with an unusable reply: {error}", self.host_id)
            }
            other => format!("{} unreachable: {other}", self.host_id),
        }
    }

    fn parse(raw: &[u8]) -> Result<Value, HttpError> {
        if raw.is_empty() {
            return Ok(json!({"ok": true}));
        }
        serde_json::from_slice(raw).map_err(|error| HttpError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, error)))
    }

    /// The one transport for a known machine, including reads and the identity question.
    fn ask(&self, path: &str, payload: Option<&Value>, timeout: u64) -> Result<(Value, bool), HttpError> {
        #[cfg(test)]
        {
            crate::tests::DocumentHeld::forbid("ScoutCall::ask");
            crate::tests::Asked::note(path, timeout);
        }
        let mut fields = ScoutAuth::fields(self.app);
        fields.push((ScoutTarget::HEADER, Percent::encode(&self.host_id)));
        let (method, body, mark) = match payload {
            Some(value) => {
                fields.push(("Content-Type", "application/json".to_string()));
                ("POST", PythonJson::spaced(value), if self.checks { ScoutTarget::MARK } else { "" })
            }
            None => ("GET", String::new(), ""),
        };
        let url = format!("{}{path}{mark}", self.agent_url);
        let answer = self.app.http.ask(method, &url, &fields, body.as_bytes(), Duration::from_secs(timeout))?;
        // A report describes the scout that used this address then. Only this reply can confirm who checked this read.
        let checked = answer.head.headers.all(ScoutTarget::HEADER) == [Percent::encode(&self.host_id)];
        Ok((Self::parse(&answer.text(64 << 20)?)?, checked))
    }

    /// This refusal means the order definitely did not run. A lost answer to an order is different.
    pub(crate) fn wrong_machine(error: &AppError) -> bool {
        error.said.as_ref().is_some_and(|said| said.key == Self::OTHER)
    }

    /// No order could reach the requested machine. A lost answer or a start already underway can still need a state read.
    pub(super) fn blocked(error: &AppError) -> bool {
        Self::wrong_machine(error) || Self::unanswered(error)
    }

    /// The machine gave no answer. An identity check timed out or returned no usable id, and no order was sent; or the order itself got none, and may have run
    /// all the same (`post_or_silent`, `post_keyed`).
    pub(super) fn unanswered(error: &AppError) -> bool {
        error.said.as_ref().is_some_and(|said| said.key == Self::SILENT)
    }

    const SILENT: &'static str = "engineMachineSilent";
    const OTHER: &'static str = "driverOtherMachine";

    /// Compare only the report id, never the displayed name, hostname or address.
    fn answers(&self, said: Result<String, AppError>) -> Result<(), AppError> {
        let host = self.host_id();
        let other = said.map_err(|why| Self::silent(self.app, host, &why.message))?;
        if other == host {
            return Ok(());
        }
        let [name, actual] = self.app.admin.read(|doc| [host, &other].map(|id| HostRecord::shown_name(doc, id)));
        let words = format!("{name}: another machine answers at its address: {actual}");
        if self.app.scout_warnings.changed(host, &other) {
            Log::line(&format!("[scout] {words}"));
        }
        Err(AppError::with_status(words, 502).said(Self::OTHER, [("host", name), ("other", actual)]))
    }

    /// Only this status together with the answering scout's id is an address refusal.
    fn refusal(&self, failure: &HttpError) -> Option<AppError> {
        let HttpError::Status(ScoutTarget::WRONG, body) = failure else { return None };
        let said: Value = serde_json::from_str(body).ok()?;
        let id = said.get(ScoutTarget::ACTUAL).filter(|id| id.is_string())?;
        self.answers(FleetClient::validate_id(Some(id))).err()
    }

    const PROBE_TIMEOUT: u64 = 10;

    fn probe(&self, timeout: u64) -> Result<(), AppError> {
        let (who, _) = self
            // Earlier scouts gather GPU facts here. A busy card can take several seconds.
            .ask("/api/pairing", None, timeout)
            .map_err(|why| self.refusal(&why).unwrap_or_else(|| Self::silent(self.app, self.host_id(), &why.to_string())))?;
        let id = who.get("hostId").filter(|id| id.is_string());
        self.answers(FleetClient::validate_id(id))
    }

    /// A marked POST is safe on an old scout too. A read needs confirmation from the actual reply before storage.
    pub(super) fn check_legacy(&self, checked: bool) -> Result<(), AppError> {
        self.check_legacy_within(checked, Self::PROBE_TIMEOUT)
    }

    /// A driver look has to fit both checks and the package read into one proxy request.
    pub(super) fn check_legacy_within(&self, checked: bool, timeout: u64) -> Result<(), AppError> {
        if checked { Ok(()) } else { self.probe(timeout) }
    }

    fn sent(
        &self,
        path: &str,
        payload: &Value,
        timeout: u64,
        refused: impl FnOnce(HttpError) -> AppError,
    ) -> Result<Value, AppError> {
        self.check_legacy(self.checks)?;
        match self.ask(path, Some(payload), timeout) {
            Ok((answer, _)) => {
                self.app.scout_warnings.clear(self.host_id());
                Ok(answer)
            }
            Err(failure) => {
                // A pre-header scout taking this address rejects the marked path. Identify it for the operator, never retry the order.
                if self.checks && matches!(&failure, HttpError::Status(404, _) if Self::reason(&failure) == "not found") {
                    self.probe(Self::PROBE_TIMEOUT)?;
                }
                Err(self.refusal(&failure).unwrap_or_else(|| refused(failure)))
            }
        }
    }

    /// Silence or an unknown path means no unpair. Pass an address refusal back so the board names the other machine.
    pub(super) fn unpair(&self) -> Result<bool, AppError> {
        let result = self.sent("/api/unpair", &json!({}), 10, |failure| match failure {
            HttpError::Status(404, _) | HttpError::Io(_) | HttpError::BadAddress(_) => {
                Self::silent(self.app, self.host_id(), &failure.to_string())
            }
            HttpError::Status(..) => AppError::with_status(
                format!("the scout of {} refused to let go: {}", self.host_id(), Self::reason(&failure)),
                502,
            ),
        });
        match result {
            Ok(_) => Ok(true),
            Err(why) if Self::unanswered(&why) => Ok(false),
            Err(why) => Err(why),
        }
    }

    /// Calls the scout; a failure is a legible refusal (`Unmet::told`).
    pub fn post(&self, path: &str, payload: &Value, timeout: u64) -> Result<Value, AppError> {
        self.post_heard(path, payload, timeout).map_err(|unmet| unmet.refusal)
    }

    /// Calls the scout as `post` does, and a failure says whether the machine is silent: whoever has more to ask of it does not wait for it again (#768).
    pub fn post_heard(&self, path: &str, payload: &Value, timeout: u64) -> Result<Value, Unmet> {
        let mut silent = false;
        let said = self.sent(path, payload, timeout, |failure| {
            silent = failure.is_silence();
            Unmet::told(&failure, self.words_of(&failure))
        });
        // A scout of before is asked first who it is, and that may be the question nobody answered.
        said.map_err(|refusal| Unmet { silent: silent || Self::unanswered(&refusal), refusal })
    }

    /// Calls the scout as `post` does, and a refusal keeps the status the scout gave it: its caller tells "not now" (409) from "cannot". A scout
    /// that did not answer usably is 502. What the pages say a full shelf by goes on with it (#763).
    pub fn post_as_said(&self, path: &str, payload: &Value, timeout: u64) -> Result<Value, AppError> {
        self.sent(path, payload, timeout, |failure| {
            let (status, said) = match &failure {
                HttpError::Status(status, body) => (*status, serde_json::from_str(body).ok()),
                HttpError::BadAddress(_) | HttpError::Io(_) => (502, None),
            };
            AppError { message: self.words_of(&failure), status, said: said.as_ref().and_then(GroupCopies::said) }
        })
    }

    /// Calls the scout as `post_as_said` does, and a refusal carries the key the pages have words for (#760): the machine is silent, or it refuses and why, in
    /// its own words. It is called what the board calls it.
    pub fn post_keyed(&self, path: &str, payload: &Value, timeout: u64) -> Result<Value, AppError> {
        self.sent(path, payload, timeout, |failure| {
            let (why, status) = match &failure {
                HttpError::Status(status, _) => (Self::reason(&failure), *status),
                HttpError::Io(error) if !failure.is_silence() => (format!("an unusable reply: {error}"), 502),
                HttpError::Io(_) | HttpError::BadAddress(_) => {
                    return Self::silent(self.app, &self.host_id, &failure.to_string());
                }
            };
            let name = self.app.admin.read(|doc| HostRecord::shown_name(doc, &self.host_id));
            AppError::with_status(format!("{name}: {why}"), status).said("engineMachineRefused", [("host", name), ("why", why)])
        })
    }

    /// The refusal of a machine that does not answer, `why` in the words of the connection.
    pub fn silent(app: &App, host_id: &str, why: &str) -> AppError {
        let name = app.admin.read(|doc| HostRecord::shown_name(doc, host_id));
        AppError::with_status(format!("{name} does not answer: {why}"), 502).said(Self::SILENT, [("host", name)])
    }

    fn got(&self, path: &str, timeout: u64, refused: impl FnOnce(HttpError) -> AppError) -> Result<(Value, bool), AppError> {
        self.ask(path, None, timeout).map_err(|failure| self.refusal(&failure).unwrap_or_else(|| refused(failure)))
    }

    /// A fresh report for a decision that depends on this machine, with the board's words for silence.
    pub(super) fn report(&self) -> Result<Value, AppError> {
        super::reports::FleetReads::of(self.app)
            .said(self)
            .map_err(|why| if why.said.is_some() { why } else { Self::silent(self.app, self.host_id(), &why.message) })
    }

    /// The current state, with silence distinguished from an address refusal.
    pub(super) fn state(&self, timeout: u64) -> Result<Value, AppError> {
        let (state, _) = self.got("/api/state", timeout, |why| Self::silent(self.app, self.host_id(), &why.to_string()))?;
        self.answers(HostRecord::reported_id(&state))?;
        Ok(state)
    }

    /// A refused call embedded in a larger answer still carries the page's key and parameters.
    pub(super) fn failed(mut fields: Value, error: &AppError) -> Value {
        Coerce::put(&mut fields, "ok", json!(false));
        Coerce::extend(&mut fields, &error.answer());
        fields
    }

    /// Asks the scout for something; a failure is an answer that says so.
    pub fn read(&self, path: &str, timeout: u64) -> Value {
        self.reading(path, timeout).0
    }

    /// A reading and whether this very reply confirms the addressee. Check before storing anything from it.
    pub(super) fn reading(&self, path: &str, timeout: u64) -> (Value, bool) {
        self.got(path, timeout, |failure| AppError::with_status(self.words_of(&failure), 502))
            .unwrap_or_else(|failure| (Self::failed(json!({}), &failure), false))
    }

    /// Asks the scout for what a scout of before may not know: `None` when it answers 404, for it has no such path — which is not an
    /// answer of "nothing". Any other failure is a legible refusal, 502: a scout's own 401 would read as the board's session lost.
    pub fn read_if_known(&self, path: &str, timeout: u64) -> Result<Option<Value>, AppError> {
        match self.ask(path, None, timeout) {
            Ok((said, _)) => Ok(Some(said)),
            Err(HttpError::Status(404, _)) => Ok(None),
            Err(failure) => Err(self.refusal(&failure).unwrap_or_else(|| AppError::with_status(self.words_of(&failure), 502))),
        }
    }

    /// A failure in words for a page: a machine that does not answer is said with its key (`silent`), and what its scout said against the request is in the
    /// scout's own words. That is 502 but for a 409, «not now»: a scout's own 401 would read as the board's session lost.
    fn silent_or_refused(&self, failure: &HttpError) -> AppError {
        let status = match failure {
            HttpError::Status(409, _) => 409,
            HttpError::Status(..) => 502,
            HttpError::Io(_) if !failure.is_silence() => 502,
            HttpError::Io(_) | HttpError::BadAddress(_) => return Self::silent(self.app, &self.host_id, &failure.to_string()),
        };
        let name = self.app.admin.read(|doc| HostRecord::shown_name(doc, &self.host_id));
        AppError::with_status(format!("{name}: {}", Self::reason(failure)), status)
    }

    /// Asks the scout for something; a failure is a refusal a page has words for (`silent_or_refused`).
    pub fn read_or_silent(&self, path: &str, timeout: u64) -> Result<(Value, bool), AppError> {
        self.got(path, timeout, |failure| self.silent_or_refused(&failure))
    }

    /// Asks the scout to act; a failure is a refusal a page has words for (`silent_or_refused`).
    pub fn post_or_silent(&self, path: &str, payload: &Value, timeout: u64) -> Result<Value, AppError> {
        self.sent(path, payload, timeout, |failure| self.silent_or_refused(&failure))
    }

    /// The machine it stands on.
    pub fn host_id(&self) -> &str {
        &self.host_id
    }

    /// The address it reported.
    pub fn agent_url(&self) -> &str {
        &self.agent_url
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
