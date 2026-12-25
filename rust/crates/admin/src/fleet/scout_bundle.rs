//! The scouts this controller hands out. A release carries a bundle for each kind of machine it was built for (rules ScoutPlatform): the
//! program and its scripts, `scout-bundle*.tar.gz`, and what that file is, `scout-bundle*.json` (deploy/nas/release_ship.py). A new machine
//! takes the one of its kind through the script `/scout/install.sh`, with one command; a machine that has a scout takes the next one of its
//! kind when the board says so, and by itself after a delivery when its scout changed (ScoutFollow).

use super::scout::ScoutCall;
use crate::app::App;
use crate::store::topology::Topology;
use rules::{AppError, Coerce, ScoutPlatform};
use serde_json::{Value, json};
use std::path::PathBuf;

/// What a release says of one bundle it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleFacts {
    commit: String,
    sha256: String,
    bytes: u64,
    /// What the bundle carries, the archive's own times aside: the sum of the program and of its scripts' tree (deploy/nas/release_ship.py). Two
    /// releases of one content hand out one scout. `None` for a release built before the script said it: it cannot tell a changed scout from the same.
    content: Option<String>,
}

impl BundleFacts {
    /// The facts in `said`; `None` when a part of them is missing: a half-said bundle is no bundle. The content is said only by newer releases.
    fn read(said: &[u8]) -> Option<Self> {
        let said: Value = serde_json::from_slice(said).ok()?;
        let word = |key: &str| said.get(key).and_then(Value::as_str).filter(|word| !word.is_empty()).map(str::to_string);
        let bytes = said.get("bytes")?.as_u64()?;
        Some(Self { commit: word("commit")?, sha256: word("sha256")?, bytes, content: word("content") })
    }

    fn view(&self) -> Value {
        json!({"commit": self.commit, "sha256": self.sha256, "bytes": self.bytes})
    }

    /// The commit the release was built from.
    pub fn commit(&self) -> &str {
        &self.commit
    }

    /// Whether the release says what its scout is.
    pub fn says_content(&self) -> bool {
        self.content.is_some()
    }

    /// Whether `other` hands out the same scout: `None` when either does not say what its scout is.
    pub fn same_scout(&self, other: &Self) -> Option<bool> {
        Some(self.content.as_ref()? == other.content.as_ref()?)
    }

    /// Whether its commit and its sum are words of letters and digits alone: they land in a script that another machine runs.
    fn plain(&self) -> bool {
        [&self.commit, &self.sha256].iter().all(|word| word.chars().all(|letter| letter.is_ascii_alphanumeric()))
    }
}

/// What a machine's scout says of itself, as the machine's record keeps it from its reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningScout {
    /// The release it runs; `None` for a scout that does not say one: an older one, or one not installed as a release, has nothing to replace
    /// itself by.
    commit: Option<String>,
    /// The word of the platform it was built for, as it says it.
    platform: String,
}

impl RunningScout {
    /// What `record` says: a machine's record, or a report in its shape. A scout that names no platform is one of before 2026-11-15, built for
    /// ScoutPlatform::UNSAID.
    pub fn of(record: &Value) -> Self {
        let commit = Some(Coerce::stripped(record.get("scoutCommit"))).filter(|commit| !commit.is_empty());
        let said = Coerce::stripped(record.get("scoutPlatform"));
        let platform = if said.is_empty() { ScoutPlatform::UNSAID.word().to_string() } else { said };
        Self { commit, platform }
    }

    /// The release it runs, if it says one.
    pub fn commit(&self) -> Option<&str> {
        self.commit.as_deref()
    }

    /// The word of its platform.
    pub fn platform(&self) -> &str {
        &self.platform
    }
}

/// The bundles of this controller.
pub struct ScoutBundle<'app> {
    app: &'app App,
}

impl<'app> ScoutBundle<'app> {
    const INSTALLER: &'static str = include_str!("../../../scout/install.sh");
    /// The other machine fetches the file over its network, checks and unpacks it before it answers.
    const TAKING_SEC: u64 = 300;
    /// How much of a platform word that names none is said back.
    const ECHO: usize = 40;

    /// The bundles of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// The file a machine of `platform` fetches.
    pub fn file(&self, platform: ScoutPlatform) -> PathBuf {
        self.app.paths.project_root.join(platform.bundle())
    }

    /// What the release says of its bundle for `platform`; `None` when it carries none for it, and for every platform of a controller with
    /// nothing to hand out, such as one run from a build tree.
    pub fn facts(&self, platform: ScoutPlatform) -> Option<BundleFacts> {
        let said = std::fs::read(self.app.paths.project_root.join(platform.facts())).ok()?;
        BundleFacts::read(&said).filter(|_| self.file(platform).is_file())
    }

    /// The bundles the release carries, in the order of ScoutPlatform::ALL; none for a controller with nothing to hand out.
    pub fn carried(&self) -> Vec<(ScoutPlatform, BundleFacts)> {
        ScoutPlatform::ALL.into_iter().filter_map(|platform| Some((platform, self.facts(platform)?))).collect()
    }

    /// The bundle of `word`'s platform among `carried`; `None` for a word that names no platform, and for a platform the release carries none for.
    fn among<'a>(carried: &'a [(ScoutPlatform, BundleFacts)], word: &str) -> Option<&'a BundleFacts> {
        carried.iter().find(|(platform, _)| platform.word() == word).map(|(_, facts)| facts)
    }

    /// The bundle of the platform `scout` was built for, if the release carries one.
    pub fn facts_of(&self, scout: &RunningScout) -> Option<BundleFacts> {
        self.facts(ScoutPlatform::read(scout.platform())?)
    }

    /// What another release kept beside this one says of its bundle for `platform`: `releases/<commit>`, the folders release_ship.py keeps.
    /// `None` for one not kept here, or not said. The commit comes from a machine's report: it is found among the folders by name, never
    /// joined into a path.
    fn kept(&self, commit: &str, platform: ScoutPlatform) -> Option<BundleFacts> {
        let releases = std::fs::canonicalize(&self.app.paths.project_root).ok()?.parent()?.to_path_buf();
        let folder = std::fs::read_dir(releases).ok()?.flatten().find(|entry| entry.file_name().to_str() == Some(commit))?.path();
        BundleFacts::read(&std::fs::read(folder.join(platform.facts())).ok()?)
    }

    /// Whether the scout `scout` runs is the one this controller hands out for its platform: `None` when it cannot tell, for a scout that names
    /// no release, a platform the release carries no scout for, a release not kept here, or one that does not say what its scout is.
    pub fn same_scout(&self, scout: &RunningScout) -> Option<bool> {
        let platform = ScoutPlatform::read(scout.platform())?;
        let (facts, running) = (self.facts(platform)?, scout.commit()?);
        if facts.commit == running {
            return Some(true);
        }
        facts.same_scout(&self.kept(running, platform)?)
    }

    /// The refusal for a controller that has no bundle.
    pub fn none() -> AppError {
        AppError::with_status("this controller carries no scout: only a release built by deploy/nas/release_ship.py has one", 404)
    }

    /// The refusal for a kind of machine the release carries no scout for, with the kinds it does carry one for.
    fn none_for(word: &str, carried: &[(ScoutPlatform, BundleFacts)]) -> AppError {
        let asked: String = word.chars().take(Self::ECHO).collect();
        let kinds: Vec<&str> = carried.iter().map(|(platform, _)| platform.word()).collect();
        AppError::with_status(format!("this release carries no scout for {asked}: it carries one for {}", kinds.join(", ")), 404)
    }

    /// The file asked for by its platform's word, "" for none: an install script or a scout of before 2026-11-15 asks with none, and means
    /// ScoutPlatform::UNSAID.
    pub fn file_for(&self, asked: &str) -> Result<PathBuf, AppError> {
        let carried = self.carried();
        if carried.is_empty() {
            return Err(Self::none());
        }
        let word = if asked.is_empty() { ScoutPlatform::UNSAID.word() } else { asked };
        let platform = ScoutPlatform::read(word).filter(|platform| carried.iter().any(|(one, _)| one == platform));
        platform.map(|platform| self.file(platform)).ok_or_else(|| Self::none_for(word, &carried))
    }

    /// The controller as a new machine reaches it: the address this controller is told to give, else the one the request came to.
    fn address(&self, came_to: &str) -> Result<String, AppError> {
        let told = Coerce::strip(&self.app.paths.topology_server_url).trim_end_matches('/');
        if !told.is_empty() {
            return Ok(told.to_string());
        }
        // It lands inside a script that another machine runs.
        let plain =
            !came_to.is_empty() && came_to.chars().all(|letter| letter.is_ascii_alphanumeric() || ".-:[]".contains(letter));
        plain
            .then(|| format!("http://{came_to}"))
            .ok_or_else(|| AppError::new("the request names no usable address of this controller"))
    }

    /// The script a new machine runs, its blanks filled in: where to fetch from, and a line for each kind of machine the release carries a
    /// scout for, with what must arrive there: the machine as `uname` names it, the platform, the commit and the sum of the bundle.
    pub fn installer(&self, came_to: &str) -> Result<String, AppError> {
        let carried = self.carried();
        if carried.is_empty() {
            return Err(Self::none());
        }
        if !carried.iter().all(|(_, facts)| facts.plain()) {
            let words = "the release names its scout in words a script cannot carry: read its scout-bundle*.json";
            return Err(AppError::with_status(words, 500));
        }
        let lines: Vec<String> = carried
            .iter()
            .map(|(platform, facts)| format!("{} {} {} {}", platform.uname(), platform.word(), facts.commit, facts.sha256))
            .collect();
        Ok(Self::INSTALLER.replace("@@CONTROLLER@@", &self.address(came_to)?).replace("@@BUNDLES@@", &lines.join("\n")))
    }

    /// What `host_id`'s scout said of itself in its last report.
    fn scout_of(&self, host_id: &str) -> Result<RunningScout, AppError> {
        let host = self.app.admin.change(|doc| Topology::of(doc).hosts().get(host_id).cloned());
        let host = host.ok_or_else(|| AppError::with_status(format!("no scout has reported for host {host_id}"), 404))?;
        Ok(RunningScout::of(&host))
    }

    /// The bundle `host_id`'s scout would be handed, the one of its platform; `None` when the release carries none for it.
    pub fn for_host(&self, host_id: &str) -> Result<Option<BundleFacts>, AppError> {
        Ok(self.facts_of(&self.scout_of(host_id)?))
    }

    /// What the board shows: the release on offer for `host_id`'s kind of machine and the one it runs, each named or said to be absent, whether
    /// the two are one scout (null: cannot tell), the platform its scout was built for, the platforms the release carries a scout for, and the
    /// command that installs a scout on a new machine. An empty `host_id` asks about no machine: the release on offer is then the bundle of
    /// ScoutPlatform::UNSAID, as it was when a release carried one, and the platform is null.
    pub fn status(&self, host_id: &str, came_to: &str) -> Result<Value, AppError> {
        let scout = if host_id.is_empty() { None } else { Some(self.scout_of(host_id)?) };
        let carried = self.carried();
        let platform = scout.as_ref().map_or(ScoutPlatform::UNSAID.word(), RunningScout::platform);
        let release = Self::among(&carried, platform).map(BundleFacts::view);
        let same = scout.as_ref().and_then(|scout| self.same_scout(scout));
        let address = (!carried.is_empty()).then(|| self.address(came_to)).transpose()?;
        let command = address.map(|address| format!("curl -fsSL {address}/scout/install.sh | bash"));
        let platforms: Vec<&str> = carried.iter().map(|(platform, _)| platform.word()).collect();
        Ok(json!({
            "ok": true,
            "release": release,
            "running": scout.as_ref().and_then(RunningScout::commit),
            "sameScout": same,
            "installCommand": command,
            "platform": scout.as_ref().map(RunningScout::platform),
            "platforms": platforms,
        }))
    }

    /// The scout to tell and what to tell it, or the refusal for a controller with nothing to hand out, for a kind of machine it carries no
    /// scout for, and for a scout that cannot replace itself.
    fn handing(&self, host_id: &str) -> Result<(ScoutCall<'app>, Value), AppError> {
        let carried = self.carried();
        if carried.is_empty() {
            return Err(Self::none());
        }
        let call = ScoutCall::of_host(self.app, host_id)?;
        let scout = self.scout_of(host_id)?;
        // First, for it says the more: a scout not installed as a release takes no bundle, of any kind, and it names no platform either.
        if scout.commit().is_none() {
            let words = format!(
                "the scout on {host_id} was not installed as a release and cannot replace itself: run the command of ＋ Add scout on that machine"
            );
            return Err(AppError::with_status(words, 409));
        }
        let facts = Self::among(&carried, scout.platform()).ok_or_else(|| Self::none_for(scout.platform(), &carried))?;
        Ok((call, json!({"commit": facts.commit, "sha256": facts.sha256})))
    }

    /// Tells the machine's scout to take the release this controller carries for its kind of machine. It answers, ends, and its service starts
    /// the new one; the cells that run outlive it. A refusal says whose it is: the scout's keeps its status, and one busy for now says 409
    /// (own_release.rs).
    pub fn update(&self, host_id: &str) -> Result<Value, NotTaken> {
        let (call, offer) = self.handing(host_id).map_err(NotTaken::Controller)?;
        call.post_as_said("/api/scout/update", &offer, Self::TAKING_SEC).map_err(NotTaken::Scout)
    }
}

/// Why a release was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotTaken {
    /// This controller refused before any scout was asked: it carries no release, none for the machine's kind, or the machine's scout cannot
    /// replace itself.
    Controller(AppError),
    /// The scout refused, with its own status, or did not answer usably (502).
    Scout(AppError),
}

impl NotTaken {
    /// Busy now, or an unanswered identity question before the hand-out. Never retry a wrong address.
    pub fn retryable(&self) -> bool {
        matches!(self, Self::Scout(error) if error.status == 409 || ScoutCall::unanswered(error))
    }

    /// The refusal as the board is answered: the controller's own as it is, the scout's as 502 with its words, as before it was told apart.
    pub fn answered(self) -> AppError {
        match self {
            Self::Controller(error) => error,
            Self::Scout(error) => AppError { status: 502, ..error },
        }
    }

    /// The refusal in words, for the log.
    pub fn words(&self) -> &str {
        match self {
            Self::Controller(error) | Self::Scout(error) => &error.message,
        }
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
