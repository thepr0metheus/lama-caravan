//! The NVIDIA drivers of the machines. What is installed and what runs is read by a machine's scout; what that means is decided here (`facts`), and what may
//! be installed in its place too (`offers`). Any machine of the fleet is `MachineDriver`, by its id (#768); the switches of each are `DriverSwitches`, and who
//! goes by them is `DriverWatch`. `GpuDriver` below is the controller's own machine: a request that names none asks it, as every request did before #768.

use super::machine_scout::MachineScout;
use crate::app::App;
use facts::DriverReading;
use rules::{AppError, Coerce, PyRepr};
use serde_json::{Value, json};

mod facts;
mod machine;
mod memory;
mod offers;
mod switches;
mod watch;

pub use machine::MachineDriver;
pub use memory::DriverMemory;
pub use switches::DriverSwitches;
pub use watch::DriverWatch;

/// The driver desk of this controller.
pub struct GpuDriver<'app> {
    app: &'app App,
}

impl<'app> GpuDriver<'app> {
    /// The controller's own machine in the memory of looks: it is asked for by no id.
    const OWN: &'static str = "";
    const FACTS_TIMEOUT: u64 = 90;

    /// The desk of `app`.
    pub fn of(app: &'app App) -> Self {
        Self { app }
    }

    /// What is installed, running and available, and whether a reboot is needed.
    pub fn status(&self, force: bool) -> Result<Value, AppError> {
        let now = self.app.now();
        let kept = self.app.driver.look(Self::OWN, now).filter(|_| !force);
        let mut look = match kept {
            Some(look) => look,
            None => self.look(now)?,
        };
        Coerce::put(&mut look, "auto", DriverSwitches::own(self.app).said());
        Ok(look)
    }

    fn look(&self, now: f64) -> Result<Value, AppError> {
        let scout = MachineScout::of(self.app);
        let facts = scout.read("/api/host/driver", Self::FACTS_TIMEOUT);
        if !Coerce::truthy(facts.get("ok")) {
            let said = Coerce::text(facts.get("error"));
            let reason = if said.is_empty() { "its scout gave no answer".to_string() } else { said };
            let status = if reason == MachineScout::NO_SCOUT { 409 } else { 502 };
            return Err(AppError::with_status(
                format!("the driver of the controller's machine cannot be read: {reason}"),
                status,
            ));
        }
        let mut look = DriverReading::decided(&facts);
        Coerce::put(&mut look, "hostId", json!(scout.host_id()));
        Coerce::put(&mut look, "checkedAt", json!(now as i64));
        self.app.driver.keep(Self::OWN, now, &look);
        Ok(look)
    }

    /// The named driver installed on the controller's machine, through its scout.
    pub fn update(&self, package: &str) -> Result<Value, AppError> {
        let name = Coerce::strip(package);
        if !DriverReading::is_package(name) {
            return Err(AppError::new(format!("not a driver package: {}", PyRepr::of(name))));
        }
        self.app.driver.forget();
        MachineScout::of(self.app).post("/api/host/driver/install", &json!({"package": name}), 30)
    }

    /// The install job on the controller's machine, as its scout tells it.
    pub fn update_status(&self) -> Value {
        MachineScout::of(self.app).read("/api/host/driver/install-status", 10)
    }
}
