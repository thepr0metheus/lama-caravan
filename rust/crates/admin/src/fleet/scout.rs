//! Talking to caravan-scout on a client machine. A failure is said in words a person reads on the board, naming the machine.

use crate::app::App;
use crate::domain::client::FleetClient;
use crate::domain::host::HostRecord;
use crate::store::topology::Topology;
use plumbing::http_client::{HttpClient, HttpError};
use rules::{AppError, Coerce, GroupCopies, PythonJson, ScoutTarget};
use serde_json::{Value, json};
use std::time::Duration;
use wire::Percent;

mod identity;
mod unmet;
pub use identity::ScoutWarnings;
pub use unmet::Unmet;

/// The fleet token's field: a scout that holds a token asks for it.
pub struct ScoutAuth;

impl ScoutAuth {
    pub(super) fn to_machine(app: &App, host: &str) -> Vec<(&'static str, String)> {
        let mut fields = Self::fields(app);
        fields.push((ScoutTarget::HEADER, Percent::encode(host)));
        fields
    }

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

/// The scout of one machine.
pub struct ScoutCall<'app> {
    app: &'app App,
    host_id: String,
    agent_url: String,
    checks: bool,
    /// The moment of the controller's clock its every answer has to be here by (`ends_by`). `None`: each question waits as long as it says.
    until: Option<f64>,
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
        Ok(Self { app, host_id, agent_url, checks, until: None })
    }

    /// The same scout for whoever waits until `moment` and no longer: each question gets what is left of that time, and a second at least.
    pub(super) fn ends_by(self, moment: f64) -> Self {
        Self { until: Some(moment), ..self }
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
    fn ask(&self, path: &str, payload: Option<&Value>, timeout: u64) -> (Result<Value, HttpError>, bool) {
        let left = |until: f64| (until - self.app.clock.monotonic()).min(timeout as f64).max(1.0) as u64;
        let timeout = self.until.map_or(timeout, left);
        #[cfg(test)]
        {
            crate::tests::DocumentHeld::forbid("ScoutCall::ask");
            crate::tests::Asked::note(path, timeout);
        }
        let mut fields = ScoutAuth::to_machine(self.app, &self.host_id);
        let (method, body, mark) = match payload {
            Some(value) => {
                fields.push(("Content-Type", "application/json".to_string()));
                ("POST", PythonJson::spaced(value), if self.checks { ScoutTarget::MARK } else { "" })
            }
            None => ("GET", String::new(), ""),
        };
        let url = format!("{}{path}{mark}", self.agent_url);
        let answer = self.app.http.answer(method, &url, &fields, body.as_bytes(), Duration::from_secs(timeout));
        // A refusal from the machine itself also confirms that its address has come back to it.
        let checked =
            answer.as_ref().is_ok_and(|reply| reply.head.headers.all(ScoutTarget::HEADER) == [Percent::encode(&self.host_id)]);
        if checked {
            self.app.scout_warnings.clear(self.host_id());
        }
        let body =
            answer.and_then(|reply| HttpClient::refused_from(reply, 400)).and_then(|reply| Self::parse(&reply.text(64 << 20)?));
        (body, checked)
    }

    fn get(&self, path: &str, timeout: u64) -> Result<(Value, bool), HttpError> {
        let (answer, checked) = self.ask(path, None, timeout);
        answer.map(|body| (body, checked))
    }

    /// This refusal means the order definitely did not run. A lost answer to an order is different.
    pub(crate) fn wrong_machine(error: &AppError) -> bool {
        error.said.as_ref().is_some_and(|said| said.key == Self::OTHER)
    }

    /// No order could reach the requested machine. A lost answer or a start already underway can still need a state read.
    pub(super) fn blocked(error: &AppError) -> bool {
        Self::wrong_machine(error) || Self::unanswered(error) || Self::rolled_back(error)
    }

    /// The machine gave no answer. An identity check timed out or returned no usable id, and no order was sent; or the order itself got none, and may have run
    /// all the same (`post_keyed`).
    pub(super) fn unanswered(error: &AppError) -> bool {
        error.said.as_ref().is_some_and(|said| said.key == Self::SILENT)
    }

    fn rolled_back(error: &AppError) -> bool {
        error.said.as_ref().is_some_and(|said| said.key == Self::ROLLED_BACK)
    }

    const ROLLED_BACK: &'static str = "scoutRolledBack";
    const SILENT: &'static str = "engineMachineSilent";
    const PROBE_TIMEOUT: u64 = 10;

    fn probe(&self, timeout: u64) -> Result<(), AppError> {
        let (who, _) = self
            // Earlier scouts gather GPU facts here. A busy card can take several seconds.
            .get("/api/pairing", timeout)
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
        let (answer, checked) = self.ask(path, Some(payload), timeout);
        match answer {
            Ok(answer) => Ok(answer),
            Err(failure) => {
                // A pre-header scout taking this address rejects the marked path. Identify it for the operator, never retry the order.
                if self.checks
                    && !checked
                    && matches!(&failure, HttpError::Status(404, _) if Self::reason(&failure) == "not found")
                {
                    self.probe(Self::PROBE_TIMEOUT)?;
                    let name = self.app.admin.read(|doc| HostRecord::shown_name(doc, self.host_id()));
                    let status = refused(failure).status;
                    return Err(AppError::with_status(
                        format!("{name}: the scout is older than its last report. Wait for its next report and try again."),
                        status,
                    )
                    .said(Self::ROLLED_BACK, [("host", name)]));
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
            Err(why) if Self::unanswered(&why) || Self::rolled_back(&why) => Ok(false),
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
        self.get(path, timeout).map_err(|failure| self.refusal(&failure).unwrap_or_else(|| refused(failure)))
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
        match self.get(path, timeout) {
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
