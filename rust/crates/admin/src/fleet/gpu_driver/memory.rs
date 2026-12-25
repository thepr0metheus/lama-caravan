//! What is remembered of the drivers for a moment: the last look at each machine, and the machines an install is being asked of right now (#768).

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The memory of one controller.
#[derive(Default)]
pub struct DriverMemory {
    looks: Mutex<BTreeMap<String, (f64, Value)>>,
    asked: Mutex<BTreeSet<String>>,
}

impl DriverMemory {
    /// How long a look at a driver holds for a page that asks.
    const TTL: f64 = 120.0;

    fn looks(&self) -> MutexGuard<'_, BTreeMap<String, (f64, Value)>> {
        self.looks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn asked(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The look at `machine` that holds at `now`.
    pub(super) fn look(&self, machine: &str, now: f64) -> Option<Value> {
        self.looks().get(machine).filter(|(at, _)| (0.0..Self::TTL).contains(&(now - at))).map(|(_, look)| look.clone())
    }

    /// Keeps the look at `machine` taken at `now`.
    pub(super) fn keep(&self, machine: &str, now: f64, look: &Value) {
        self.looks().insert(machine.to_string(), (now, look.clone()));
    }

    /// Every look goes: an install changes a machine, and the controller's own machine is looked at under no id and under its own.
    pub(super) fn forget(&self) {
        self.looks().clear();
    }

    /// The right to ask `machine` for an install, until the value goes; none while another request holds it.
    pub(super) fn asking(&self, machine: &str) -> Option<Asking<'_>> {
        self.asked().insert(machine.to_string()).then(|| Asking { memory: self, machine: machine.to_string() })
    }
}

/// One request that asks a machine for an install.
pub(super) struct Asking<'memory> {
    memory: &'memory DriverMemory,
    machine: String,
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.memory.asked().remove(&self.machine);
    }
}
