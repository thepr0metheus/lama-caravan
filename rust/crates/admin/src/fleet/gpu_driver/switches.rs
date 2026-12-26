//! The two switches of a machine's driver (#768): `check`, whether the controller looks by itself for a newer one, and `install`, whether it installs that
//! by itself. Every machine has its own two, both off until a person turns them on: after an install no model starts anew on the machine until a person
//! restarts it.
//!
//! `admin.json` keeps them in `gpuDriverAuto`: the two of the controller's own machine as they were before #768, and beside them every other machine's
//! under `hosts`, by its id. So the two of before move to no other machine, and a release of before, which knows no `hosts`, leaves it as it is.

use crate::app::App;
use crate::fleet::machine_scout::MachineScout;
use crate::store::base::Document;
use rules::Coerce;
use serde_json::{Value, json};

/// The switches of one machine.
pub struct DriverSwitches<'app> {
    app: &'app App,
    /// The machine's id; none where the controller's own is meant and nothing names it.
    id: Option<String>,
    /// Whether it is the controller's own machine: its two are kept beside `hosts`, and not under it.
    is_own: bool,
}

impl<'app> DriverSwitches<'app> {
    const SECTION: &'static str = "gpuDriverAuto";
    const HOSTS: &'static str = "hosts";

    /// Of the controller's own machine.
    pub fn own(app: &'app App) -> Self {
        Self { app, id: None, is_own: true }
    }

    /// Of machine `host_id`, which may be the controller's own.
    pub fn of(app: &'app App, host_id: &str) -> Self {
        let is_own = MachineScout::of(app).host_id() == host_id;
        Self { app, id: Some(host_id.to_string()), is_own }
    }

    /// The machine's id under `hosts`; none for the controller's own.
    fn host(&self) -> Option<&str> {
        self.id.as_deref().filter(|_| !self.is_own)
    }

    fn object(said: Option<&Value>) -> Value {
        said.filter(|said| said.is_object()).cloned().unwrap_or_else(|| json!({}))
    }

    /// What `doc` keeps for this machine; none where nobody touched its switches.
    fn row<'doc>(&self, doc: &'doc Document) -> Option<&'doc Value> {
        let section = doc.get(Self::SECTION)?;
        match self.host() {
            None => Some(section),
            Some(id) => section.get(Self::HOSTS)?.get(id),
        }
    }

    /// `{check, install, lastCheckAt, lastInstall}`, as the page draws them.
    pub fn said(&self) -> Value {
        let row = Self::object(self.app.admin.read(|doc| self.row(doc).cloned()).as_ref());
        json!({
            "check": Coerce::truthy(row.get("check")),
            "install": Coerce::truthy(row.get("install")),
            // absent-ok: `int(saved.get("lastCheckAt") or 0)`: a check never made is one long ago.
            "lastCheckAt": Coerce::whole(row.get("lastCheckAt")),
            "lastInstall": row.get("lastInstall").filter(|said| Coerce::truthy(Some(*said))),
        })
    }

    /// Whether a newer driver is installed with nobody asked.
    pub(super) fn installs(&self) -> bool {
        self.app.admin.read(|doc| Coerce::truthy(self.row(doc).and_then(|row| row.get("install"))))
    }

    /// Both set together: an install needs a check.
    pub fn set(&self, payload: &Value) -> Value {
        let install = Coerce::truthy(payload.get("install"));
        self.write(&json!({"check": Coerce::truthy(payload.get("check")) || install, "install": install}));
        self.said()
    }

    /// The machine was looked at, at `now`.
    pub(super) fn checked(&self, now: i64) {
        self.write(&json!({"lastCheckAt": now}));
    }

    /// The machine said at `now` that it has `version` of `package`, installed with nobody asked.
    pub(super) fn installed(&self, package: &str, version: &str, now: i64) {
        self.write(&json!({"lastInstall": {"package": package, "version": version, "at": now}}));
    }

    /// `fields` over what is kept for this machine; what is kept for the others stays.
    fn write(&self, fields: &Value) {
        self.app.admin.saving(|doc| {
            let mut section = Self::object(doc.get(Self::SECTION));
            if let Some(id) = self.host() {
                let mut hosts = Self::object(section.get(Self::HOSTS));
                let mut row = Self::object(hosts.get(id));
                Coerce::extend(&mut row, fields);
                Coerce::put(&mut hosts, id, row);
                Coerce::put(&mut section, Self::HOSTS, hosts);
            } else {
                Coerce::extend(&mut section, fields);
            }
            doc.insert(Self::SECTION.to_string(), section);
        });
    }

    /// The machines looked at with nobody asked, each by its id. The controller's own is among them when a scout answers for it.
    pub(super) fn watched(app: &App) -> Vec<String> {
        let own = MachineScout::of(app).host_id();
        let is_on = |row: &Value| Coerce::truthy(row.get("check"));
        app.admin.read(|doc| {
            let section = doc.get(Self::SECTION);
            let hosts = section.and_then(|section| section.get(Self::HOSTS)).and_then(Value::as_object);
            let others = hosts.into_iter().flatten().filter(|(id, row)| **id != own && is_on(row)).map(|(id, _)| id.clone());
            let itself = (!own.is_empty() && section.is_some_and(is_on)).then(|| own.clone());
            others.chain(itself).collect()
        })
    }

    /// The switches of a machine that leaves the caravan go with it, the controller's own too: one that comes back has both off, as any other new one. The
    /// others' stay. The controller's own may have a row under `hosts` besides, of the days when it was taken for another machine: its computer had two records,
    /// or another name. That row goes too, or it would be the machine's again.
    pub fn forget(&self, doc: &mut Document) {
        let Some(section) = doc.get_mut(Self::SECTION).and_then(Value::as_object_mut) else {
            return;
        };
        if self.is_own {
            section.retain(|word, _| word == Self::HOSTS);
        }
        let hosts = section.get_mut(Self::HOSTS).and_then(Value::as_object_mut);
        if let (Some(hosts), Some(id)) = (hosts, &self.id) {
            hosts.shift_remove(id);
        }
    }
}
