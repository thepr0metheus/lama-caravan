//! The pieces of a copy a machine's scout makes (#225): a repository's snapshot and the version's wheels, which need git and pip, which
//! the controller's image does not have. Asked for with the version's plan, followed through the scout's job — its lines said in the
//! controller's job under the machine's name —, then each piece taken from the scout straight at the address it reported (not through
//! the reverse proxy: a body sent to the controller would be held in its memory whole) and checked by the SHA-256 and the size the scout
//! said; then the scout's folder is let go. A scout of 2.67.0 or newer also says what the copy holds of the version's Python packages
//! (#323, `CopyWheels`); an older one says nothing of them.

use super::inventory::{CopyPiece, PieceKind};
use super::save::{CopyFetch, MadePiece};
use super::wheels::CopyWheels;
use crate::app::App;
use crate::fleet::engine_installs::EngineInstalls;
use crate::fleet::scout::{ScoutAuth, ScoutCall};
use rules::{AppError, Coerce, EnginePlan, EngineSource};
use serde_json::{Map, Value, json};
use std::time::Duration;
use wire::Percent;

/// The pieces one machine's scout makes for one copy.
pub struct ScoutMade<'app> {
    scout: ScoutCall<'app>,
    app: &'app App,
}

impl<'app> ScoutMade<'app> {
    /// The scout that makes a copy's pieces and hands them out.
    pub const SCOUT: [u32; 3] = [2, 60, 0];
    const ASK: u64 = 60;
    const FOLLOW: u64 = 10;
    /// Between two looks at the scout's job.
    const PAUSE: Duration = Duration::from_secs(2);
    /// How many looks a copy may take: two hours, a large repository with its submodules or a framework's wheels.
    const LOOKS: u32 = 3600;

    /// The scout of `host_id`, when it makes a copy's pieces: a machine that never reported is 404, an older scout is refused in words that
    /// say what to do (409).
    pub fn of(app: &'app App, host_id: &str) -> Result<Self, AppError> {
        Ok(Self { scout: EngineInstalls::scout_of(app, host_id, Self::SCOUT, "make a copy's pieces")?, app })
    }

    /// The machine.
    pub fn host_id(&self) -> &str {
        self.scout.host_id()
    }

    /// The pieces of `plan`'s copy the scout makes, taken into the store through `fetch`, and what the scout said of the version's
    /// wheels: none from a scout that says nothing of them.
    pub fn take(&self, plan: &EnginePlan, fetch: &CopyFetch<'_>) -> Result<(Vec<CopyPiece>, Option<CopyWheels>), String> {
        let host = self.scout.host_id().to_string();
        fetch.job.say(&format!("asking {host} for the pieces a scout makes: a snapshot, the wheels"));
        self.scout
            .post_as_said("/api/engines/copy", &json!({"plan": plan.json()}), Self::ASK)
            .map_err(|refused| refused.message)?;
        let status = self.follow(fetch)?;
        if status.get("rc") != Some(&json!(0)) {
            return Err(format!("{host} did not make the pieces: {}", Coerce::text(status.get("error"))));
        }
        let made = Self::made(plan, &host, status.get("pieces"))?;
        let wheels = Self::wheels(&host, status.get("wheels"))?;
        let fields = ScoutAuth::fields(self.app);
        let mut pieces = Vec::new();
        for piece in &made {
            let url = format!("{}/api/engines/copy-piece?name={}", self.scout.agent_url(), Percent::encode(&piece.name));
            pieces.push(fetch.take_made(&url, &fields, piece)?);
        }
        if let Err(refused) = self.scout.post_as_said("/api/engines/copy-done", &json!({}), Self::ASK) {
            fetch.job.say(&format!("{host} did not let its copy's folder go: {} — its next copy does", refused.message));
        }
        Ok((pieces, wheels))
    }

    /// What the scout said of the version's wheels, its words of a machine said with the machine's name; none when it said nothing of
    /// them — a scout older than 2.67.0. Said otherwise than the controller reads, it refuses the copy.
    fn wheels(host: &str, said: Option<&Value>) -> Result<Option<CopyWheels>, String> {
        let Some(said) = said.filter(|said| !said.is_null()) else {
            return Ok(None);
        };
        let read = CopyWheels::read(said)
            .map_err(|why| format!("{host} said of the wheels what the controller does not read: {why}"))?;
        Ok(Some(match read {
            CopyWheels::None(why) => CopyWheels::None(format!("{host}: {why}")),
            CopyWheels::Unsaid(why) => CopyWheels::Unsaid(format!("{host}: {why}")),
            held @ CopyWheels::Held { .. } => held,
        }))
    }

    /// The scout's job, followed until it ends: each new line said in the controller's job under the machine's name.
    fn follow(&self, fetch: &CopyFetch<'_>) -> Result<Value, String> {
        let host = self.scout.host_id();
        let mut since = 0u64;
        for _ in 0..Self::LOOKS {
            let status = self.scout.read(&format!("/api/engines/copy-status?since={since}"), Self::FOLLOW);
            if status.get("ok") == Some(&json!(false)) {
                return Err(format!("{host} does not answer: {}", Coerce::text(status.get("error"))));
            }
            for line in status.get("lines").and_then(Value::as_array).into_iter().flatten() {
                fetch.job.say(&format!("{host}: {}", Coerce::text(Some(line))));
            }
            since = status.get("next").and_then(Value::as_u64).unwrap_or(since);
            if status.get("done") == Some(&json!(true)) && status.get("running") != Some(&json!(true)) {
                return Ok(status);
            }
            std::thread::sleep(Self::PAUSE);
        }
        Err(format!("{host} has made its pieces for two hours and has not ended"))
    }

    /// The pieces the scout said it made, each a snapshot or wheels of a name, a SHA-256 and a size; a piece said otherwise is no piece,
    /// and refuses the copy. A snapshot carries its repository and its commit; every piece the machine that made it.
    fn made(plan: &EnginePlan, host: &str, said: Option<&Value>) -> Result<Vec<MadePiece>, String> {
        let said = said.and_then(Value::as_array).ok_or_else(|| format!("{host} said no pieces"))?;
        let repository = match &plan.source {
            EngineSource::Git { url, .. } => Some(url.clone()),
            _ => None,
        };
        let mut out = Vec::new();
        for piece in said {
            let text = |name: &str| piece.get(name).and_then(Value::as_str).filter(|word| !word.is_empty());
            let kind = text("kind").and_then(PieceKind::of).filter(|kind| matches!(kind, PieceKind::Git | PieceKind::Wheels));
            let (Some(kind), Some(name), Some(sha256), Some(bytes)) =
                (kind, text("name"), text("sha256"), piece.get("bytes").and_then(Value::as_u64))
            else {
                return Err(format!("{host} said a piece the controller does not read: {piece}"));
            };
            let mut facts = Map::new();
            for fact in ["commit", "python", "count"] {
                if let Some(value) = piece.get(fact).filter(|value| !value.is_null()) {
                    facts.insert(fact.to_string(), value.clone());
                }
            }
            facts.insert("madeOn".to_string(), json!(host));
            let url = if kind == PieceKind::Git { repository.clone() } else { None };
            out.push(MadePiece { kind, name: name.to_string(), sha256: sha256.to_string(), bytes, url, facts });
        }
        Ok(out)
    }
}
