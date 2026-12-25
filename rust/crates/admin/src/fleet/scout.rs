//! Talking to caravan-scout on a client machine. A failure is said in words a person reads on the board, naming the machine.

use crate::app::App;
use crate::domain::host::HostRecord;
use crate::store::topology::Topology;
use plumbing::http_client::HttpError;
use rules::{AppError, Coerce, GroupCopies, PythonJson};
use serde_json::{Value, json};
use std::time::Duration;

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

/// The scout of one machine.
pub struct ScoutCall<'app> {
    app: &'app App,
    host_id: String,
    agent_url: String,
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
        let agent_url = Coerce::text(host.get("agentUrl")).trim_end_matches('/').to_string();
        if agent_url.is_empty() {
            return Err(AppError::new(format!("host {host_id} reported no scout address")));
        }
        Ok(Self { app, host_id, agent_url })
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

    fn sent(&self, path: &str, payload: &Value, timeout: u64) -> Result<Value, HttpError> {
        let mut fields = vec![("Content-Type", "application/json".to_string())];
        fields.extend(ScoutAuth::fields(self.app));
        let url = format!("{}{path}", self.agent_url);
        let body = PythonJson::spaced(payload);
        let answer = self.app.http.ask("POST", &url, &fields, body.as_bytes(), Duration::from_secs(timeout));
        answer.and_then(|answer| answer.text(64 << 20).map_err(HttpError::Io)).and_then(|raw| Self::parse(&raw))
    }

    /// Calls the scout; a failure is a legible refusal.
    pub fn post(&self, path: &str, payload: &Value, timeout: u64) -> Result<Value, AppError> {
        self.sent(path, payload, timeout).map_err(|failure| {
            let refused = AppError::with_status(self.words_of(&failure), 502);
            match UnderWay::key(&failure) {
                Some(key) => refused.said(key, std::iter::empty::<(&str, &str)>()),
                None => refused,
            }
        })
    }

    /// Calls the scout as `post` does, and a refusal keeps the status the scout gave it: its caller tells "not now" (409) from "cannot". A scout
    /// that did not answer usably is 502. What the pages say a full shelf by goes on with it (#763).
    pub fn post_as_said(&self, path: &str, payload: &Value, timeout: u64) -> Result<Value, AppError> {
        self.sent(path, payload, timeout).map_err(|failure| {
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
        self.sent(path, payload, timeout).map_err(|failure| {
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
        AppError::with_status(format!("{name} does not answer: {why}"), 502).said("engineMachineSilent", [("host", name)])
    }

    fn got(&self, path: &str, timeout: u64) -> Result<Value, HttpError> {
        let fields = ScoutAuth::fields(self.app);
        let url = format!("{}{path}", self.agent_url);
        let answer = self.app.http.ask("GET", &url, &fields, &[], Duration::from_secs(timeout));
        answer.and_then(|answer| answer.text(64 << 20).map_err(HttpError::Io)).and_then(|raw| Self::parse(&raw))
    }

    /// Asks the scout for something; a failure is an answer that says so.
    pub fn read(&self, path: &str, timeout: u64) -> Value {
        self.got(path, timeout).unwrap_or_else(|failure| json!({"ok": false, "error": self.words_of(&failure)}))
    }

    /// Asks the scout for what a scout of before may not know: `None` when it answers 404, for it has no such path — which is not an
    /// answer of "nothing". Any other failure is a legible refusal, 502: a scout's own 401 would read as the board's session lost.
    pub fn read_if_known(&self, path: &str, timeout: u64) -> Result<Option<Value>, AppError> {
        match self.got(path, timeout) {
            Ok(said) => Ok(Some(said)),
            Err(HttpError::Status(404, _)) => Ok(None),
            Err(failure) => Err(AppError::with_status(self.words_of(&failure), 502)),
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
    pub fn read_or_silent(&self, path: &str, timeout: u64) -> Result<Value, AppError> {
        self.got(path, timeout).map_err(|failure| self.silent_or_refused(&failure))
    }

    /// Asks the scout to act; a failure is a refusal a page has words for (`silent_or_refused`).
    pub fn post_or_silent(&self, path: &str, payload: &Value, timeout: u64) -> Result<Value, AppError> {
        self.sent(path, payload, timeout).map_err(|failure| self.silent_or_refused(&failure))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_says_the_scout_s_own_words() {
        let reason = |said: &str| ScoutCall::reason(&HttpError::Status(500, said.to_string()));
        assert_eq!(reason(r#"{"error": "no disk"}"#), "no disk");
        assert_eq!(reason("plain words"), "plain words");
        assert_eq!(reason(r#"{"other": 1}"#), r#"{"other": 1}"#);
        assert_eq!(reason(""), "HTTP Error 500: Internal Server Error");
    }
}
