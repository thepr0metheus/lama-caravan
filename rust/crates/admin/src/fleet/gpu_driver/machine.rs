//! The driver of one machine of the fleet, by its id (#768): read and installed through its scout. A machine that cannot answer is refused in words that
//! say which one it is and what stands in the way, each refusal with a key for the page's languages.

use super::facts::DriverReading;
use super::memory::Asking;
use super::offers::DriverOffers;
use super::switches::DriverSwitches;
use crate::app::App;
use crate::domain::driver_outlook::DriverOutlook;
use crate::domain::host::HostRecord;
use crate::fleet::reports::FleetReads;
use crate::fleet::scout::ScoutCall;
use crate::fleet::start::ScoutVersion;
use rules::{AppError, Coerce, PyRepr};
use serde_json::{Value, json};

/// The driver of one machine.
pub struct MachineDriver<'app> {
    app: &'app App,
    scout: ScoutCall<'app>,
}

impl<'app> MachineDriver<'app> {
    /// The scout that first answered for a driver.
    const SCOUT: [u32; 3] = [2, 24, 0];
    /// A look at the packages, and the one a scout takes itself before it installs: about a second, and a minute and a half by its tools' own limits. With the
    /// short questions beside it a look ends within the minute a proxy before the browser waits, so a page hears of a slow machine from here: the limits of
    /// all its questions are 42 s together, or 52 s with two identity checks (`a_look_ends_before_a_proxy_gives_it_up`).
    const PACKAGES_TIMEOUT: u64 = 30;
    /// Each of the short questions: the install, and which machine answers.
    pub(crate) const JOB_TIMEOUT: u64 = 5;
    /// How long a press may take, in seconds: its look at the machine and the order after it. The proxy before the browser waits a minute for the two together.
    const PRESS_MOST: f64 = 55.0;
    const UNCONFIRMED: &'static str = "driverInstallUnconfirmed";
    /// What a scout says of its install beside the lines, which are the answer of `job` alone.
    const JOB_FIELDS: [&'static str; 6] = ["running", "startedAt", "tag", "done", "rc", "error"];

    /// The driver of machine `host_id` of `app`; 404 for a machine no scout reported.
    pub fn of(app: &'app App, host_id: &str) -> Result<Self, AppError> {
        Ok(Self { app, scout: ScoutCall::of_host(app, host_id)? })
    }

    /// Every machine with a scout, in the board's order: `[{hostId, name, online, waiting, cards, auto}]`, by what the records say. Nobody is asked, so a machine
    /// that is off holds up no page.
    pub fn listed(app: &App) -> Vec<Value> {
        let hosts = FleetReads::of(app).hosts();
        let with_scout = hosts.iter().filter(|row| Coerce::truthy(row.get("agentUrl")));
        with_scout
            .map(|row| {
                let brief = HostRecord::brief(row);
                let auto = DriverSwitches::of(app, &Coerce::text(brief.get("id"))).said();
                json!({"hostId": brief.get("id"), "name": brief.get("name"), "online": brief.get("online"), "waiting": brief.get("waiting"), "cards": Self::cards(row), "auto": auto})
            })
            .collect()
    }

    /// The switches of the machine's driver.
    pub fn switches(&self) -> DriverSwitches<'app> {
        DriverSwitches::of(self.app, self.scout.host_id())
    }

    /// The names of the NVIDIA cards `said` lists: by `nvidia-smi`, and by `lspci` where no driver answers. `None` for a machine that has a driver and names no
    /// card: they were not read, and that is no machine without one.
    fn cards(said: &Value) -> Option<Vec<String>> {
        let names: Vec<String> =
            said.get("gpus").and_then(Value::as_array).into_iter().flatten().map(|card| Coerce::text(card.get("name"))).collect();
        let has_driver = said.get("driver").is_some_and(Value::is_object);
        (!names.is_empty() || !has_driver).then_some(names)
    }

    fn name(&self) -> String {
        self.app.admin.read(|doc| HostRecord::shown_name(doc, self.scout.host_id()))
    }

    /// What the machine says of itself now, in two seconds or not at all: one that is off is said so at once, and one with an older scout or without a card is
    /// not asked about its packages.
    fn heard(&self) -> Result<Value, AppError> {
        let said = self.scout.report()?;
        let have = Coerce::text(said.get("scoutVersion"));
        if ScoutVersion::older(&have, &Self::SCOUT) {
            let (name, need) = (self.name(), Self::SCOUT.map(|part| part.to_string()).join("."));
            let words = format!("{name}: its scout {have} does not read the driver — update the scout to {need}");
            return Err(
                AppError::with_status(words, 409).said("driverScoutOld", [("host", name), ("have", have), ("need", need)])
            );
        }
        if Self::cards(&said).is_some_and(|cards| cards.is_empty()) {
            let name = self.name();
            let words = format!("{name} has no NVIDIA card: there is no driver to read or install");
            return Err(AppError::with_status(words, 409).said("driverNoCards", [("host", name)]));
        }
        Ok(said)
    }

    /// The driver as it was looked at in the last two minutes, or now when `force` asks so.
    pub fn status(&self, force: bool) -> Result<Value, AppError> {
        let kept = if force { None } else { self.app.driver.look(self.scout.host_id(), self.app.now()) };
        let mut look = match kept {
            Some(look) => look,
            None => self.look()?,
        };
        // A machine may be called otherwise since the look was kept, and its switches turned.
        Coerce::put(&mut look, "name", json!(self.name()));
        Coerce::put(&mut look, "auto", self.switches().said());
        Ok(look)
    }

    /// A look at the machine now: its driver, what it is offered, what its next boot loads, and its install. Kept for the pages that ask next, unless an
    /// install ran while the packages were read, or began or ended meanwhile: they are then of neither side.
    fn look(&self) -> Result<Value, AppError> {
        let now = self.app.now();
        let said = self.heard()?;
        let before = self.job()?;
        let (facts, _) = self.scout.read_or_silent("/api/host/driver", Self::PACKAGES_TIMEOUT)?;
        let job = self.job()?;
        let mut look = DriverReading::decided(&facts);
        let list = |key: &str| Coerce::list(facts.get(key));
        let outlook = DriverOutlook::new(said.get("driver").unwrap_or(&Value::Null)); // absent-ok: a machine with no driver says none, and so does the outlook
        let of_job = Self::JOB_FIELDS.map(|field| (field.to_string(), job.get(field).cloned().unwrap_or(Value::Null))); // absent-ok: not said is `null`
        let more = json!({
            "hostId": self.scout.host_id(), "cards": Self::cards(&said), "offers": DriverOffers::of(&list("installed"), &list("available")),
            "nextBoot": outlook.next_boot(), "job": Value::Object(of_job.into_iter().collect()), "checkedAt": now as i64,
        });
        Coerce::extend(&mut look, &more);
        if !Self::runs(&job) && before == job {
            self.app.driver.keep(self.scout.host_id(), now, &look);
        }
        Ok(look)
    }

    fn runs(job: &Value) -> bool {
        Coerce::truthy(job.get("running"))
    }

    /// The current or last install, including its lines. A reply without the scout's identity needs a separate check.
    pub fn job(&self) -> Result<Value, AppError> {
        let (job, checked) = self.scout.read_or_silent("/api/host/driver/install-status", Self::JOB_TIMEOUT)?;
        self.scout.check_legacy_within(checked, Self::JOB_TIMEOUT)?;
        Ok(job)
    }

    /// `version` of `package` installed as a job of the machine's: what a page offered and a person pressed, or nothing. The page hears of it within
    /// `PRESS_MOST`, whatever the machine is busy with; the machine goes on without it.
    pub fn update(self, package: &str, version: &str) -> Result<Value, AppError> {
        let until = self.app.clock.monotonic() + Self::PRESS_MOST;
        let pressed = Self { app: self.app, scout: self.scout.ends_by(until) };
        pressed.offered(package, version)?.install().map(|begun| begun.job)
    }

    /// `version` of `package`, which the machine is still offered. It is looked at anew for that, so a version that moved on since the page looked is refused
    /// and never swapped for another; and one request at a time asks a machine, so two presses are one install.
    pub(super) fn offered(&self, package: &str, version: &str) -> Result<StandingOffer<'_, 'app>, AppError> {
        let (package, version) = (Coerce::strip(package), Coerce::strip(version));
        if !DriverReading::is_package(package) {
            return Err(AppError::new(format!("not a driver package: {}", PyRepr::of(package))));
        }
        if version.is_empty() {
            return Err(AppError::new("version is required: the one that was offered"));
        }
        let Some(asking) = self.app.driver.asking(self.scout.host_id()) else {
            return Err(self.under_way());
        };
        let look = self.look()?;
        let before = look.get("job").cloned().unwrap_or(Value::Null); // absent-ok: a look that says no job has none that runs
        if Self::runs(&before) {
            return Err(self.under_way());
        }
        let is_it =
            |offer: &Value| offer.get("package") == Some(&json!(package)) && offer.get("version") == Some(&json!(version));
        if !look.get("offers").and_then(Value::as_array).into_iter().flatten().any(is_it) {
            let name = self.name();
            let words = format!("{name}: {package} {version} is not offered any more: look at the driver again");
            let said = [("host", name.as_str()), ("package", package), ("version", version)];
            return Err(AppError::with_status(words, 409).said("driverOfferGone", said));
        }
        Ok(StandingOffer { driver: self, package: package.to_string(), version: version.to_string(), before, _asking: asking })
    }

    /// The install of `standing`, whose request got no answer, as this machine tells of it: the job of that package it did not have when the offer was looked at.
    /// None while there is no such job: its scout reads the packages first, or the request never came.
    pub(super) fn begun(&self, standing: &StandingOffer<'_, '_>) -> Result<Option<BegunInstall>, AppError> {
        let begun = standing.begun(self.job()?);
        let is_of_package = begun.job.get("tag") == Some(&json!(format!("driver:{}", standing.package)));
        Ok(Some(begun).filter(|begun| is_of_package && !begun.is(&standing.before)))
    }

    /// How the install `begun` stands now. That its job is over says half of it: under Secure Boot an older scout's script goes on after an `apt` that failed
    /// and ends with the code of its last command. So the machine is looked at, and what it has decides. A scout that started anew remembers no install, while
    /// `apt` goes on without it: that is no end, and a machine that does not have the package yet may still get it. A job begun at another time is somebody
    /// else's: a scout begins one when the last is over, and the driver that is there then may be of either.
    pub(super) fn how(&self, begun: &BegunInstall) -> Result<InstallStands, AppError> {
        let job = self.job()?;
        let is_its = begun.is(&job);
        if !is_its && !BegunInstall::is_none(&job) {
            return Ok(InstallStands::Failed(
                "was followed by another one: whose the driver there is now is not known".to_string(),
            ));
        }
        if Self::runs(&job) {
            return Ok(InstallStands::Runs);
        }
        if let Some(code) = job.get("rc").and_then(Value::as_i64).filter(|code| *code != 0) {
            return Ok(InstallStands::Failed(format!("ended with code {code}")));
        }
        let look = self.look()?;
        Ok(match begun.version_in(&Coerce::list(look.get("installedAll"))) {
            Some(version) => InstallStands::Done(version),
            None if is_its => InstallStands::Failed("is over, and the machine does not have it".to_string()),
            None => InstallStands::Unknown,
        })
    }

    /// The order to install left, and no answer to it came: the scout reads the packages before it says a word. The machine may be installing by now.
    fn unconfirmed(&self) -> AppError {
        let name = self.name();
        let words =
            format!("{name} has not confirmed the install: its driver may be installing already — look at it again in a minute");
        AppError::with_status(words, 502).said(Self::UNCONFIRMED, [("host", name)])
    }

    /// Whether `refusal` is of an order that may have run all the same.
    pub(super) fn is_unconfirmed(refusal: &AppError) -> bool {
        refusal.said.as_ref().is_some_and(|said| said.key == Self::UNCONFIRMED)
    }

    fn under_way(&self) -> AppError {
        let name = self.name();
        AppError::with_status(format!("{name} installs a driver already: wait for it to end"), 409)
            .said("driverInstallRuns", [("host", name)])
    }
}

/// An offer the machine had a moment ago, when it was looked at for it. While this is held, no other request asks that machine for an install.
pub(super) struct StandingOffer<'driver, 'app> {
    driver: &'driver MachineDriver<'app>,
    package: String,
    version: String,
    /// The last job its scout told of then: that one is over, and no install of this offer.
    before: Value,
    _asking: Asking<'app>,
}

impl StandingOffer<'_, '_> {
    /// Installed as a job of the machine's. The scout installs what `apt` has for the package at that moment, and it reads no new lists for it.
    pub(super) fn install(&self) -> Result<BegunInstall, AppError> {
        let driver = self.driver;
        let named = json!({"package": self.package});
        let most = MachineDriver::PACKAGES_TIMEOUT;
        let asked = driver.scout.post_or_lost("/api/host/driver/install", &named, most, || driver.unconfirmed());
        driver.app.driver.forget();
        // The scout says 409 for one thing: an install it has begun already, whoever asked for it.
        let job = asked.map_err(|refused| if refused.status == 409 { driver.under_way() } else { refused })?;
        Ok(self.begun(job))
    }

    fn begun(&self, job: Value) -> BegunInstall {
        BegunInstall { package: self.package.clone(), version: self.version.clone(), job }
    }
}

/// An install a machine was asked for: what it was offered, and the job its scout began for it.
pub(super) struct BegunInstall {
    package: String,
    version: String,
    job: Value,
}

impl BegunInstall {
    /// Whether `job`, the one its scout tells of now, is this install's. The scout knows the last one alone, and none once it started anew.
    fn is(&self, job: &Value) -> bool {
        ["startedAt", "tag"].iter().all(|field| self.job.get(*field) == job.get(*field))
    }

    /// Whether `job` tells of no install at all: what a scout has to say once it started anew.
    fn is_none(job: &Value) -> bool {
        !Coerce::truthy(job.get("startedAt"))
    }

    /// The version `installed` has of the package, when it is the one offered, or the later one `apt` had by then.
    fn version_in(&self, installed: &[Value]) -> Option<String> {
        let offered = DriverReading::version_key(&self.version);
        let its = installed.iter().filter(|row| Coerce::text(row.get("package")) == self.package);
        its.map(|row| Coerce::text(row.get("version"))).find(|version| DriverReading::version_key(version) >= offered)
    }
}

/// How an install stands, as its machine says it.
pub(super) enum InstallStands {
    /// It runs.
    Runs,
    /// Nobody can say: its scout started anew and remembers no install, and the machine does not have the package yet.
    Unknown,
    /// It is over, and the machine has this version of the package.
    Done(String),
    /// It is over, and it is no install: why.
    Failed(String),
}
