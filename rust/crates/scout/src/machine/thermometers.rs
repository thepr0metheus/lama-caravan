//! The kernel's thermometers as any user reads them: `/sys/class/hwmon/hwmonN/temp*_*` (issue #340). Neither `lm-sensors` nor `smartctl` is
//! asked: a machine of the fleet need not have them, and the kernel's own files say the same without root. What the fields mean — which is a
//! sensor of its own, which part it measures, which reading no machine says — is `rules::Temperatures`'s: this only reads the files.

use super::SysRoot;
use rules::{HwmonChip, HwmonField};

/// The chips of one `hwmon` folder.
pub struct Thermometers<'a> {
    /// The folder of the chips: `/sys/class/hwmon` on a machine (`ScoutPaths::hwmon`), a test's folder in a test.
    hwmon: &'a SysRoot,
}

impl<'a> Thermometers<'a> {
    /// The chips under `hwmon`.
    pub fn new(hwmon: &'a SysRoot) -> Self {
        Self { hwmon }
    }

    /// Whether the kernel shows the folder at all: a Linux with none has nothing to read from, which is not a machine with no sensor (#371).
    pub fn folder(&self) -> bool {
        self.hwmon.has("/")
    }

    /// Each chip that says its name, its temperature fields by N; none where there is no such folder (a Mac).
    pub fn chips(&self) -> Vec<HwmonChip> {
        self.hwmon.names("/").iter().filter_map(|folder| self.chip(folder)).collect()
    }

    /// A chip that says no name is one the rule could not name from one look to the next: it is not read.
    fn chip(&self, folder: &str) -> Option<HwmonChip> {
        let name = self.hwmon.text(&format!("{folder}/name"))?;
        let mut numbers: Vec<u32> = self
            .hwmon
            .names(folder)
            .iter()
            .filter_map(|file| file.strip_prefix("temp")?.strip_suffix("_input")?.parse().ok())
            .collect();
        numbers.sort_unstable();
        let fields = numbers.into_iter().map(|number| self.field(folder, number)).collect();
        Some(HwmonChip { folder: folder.to_string(), name, device: self.hwmon.link_name(&format!("{folder}/device")), fields })
    }

    /// `tempN_label`, `_input`, `_fault`, `_enable`: what each says, none for a file the driver has not or the kernel would not read (an
    /// NVMe disk's sensor asleep, a board chip with nothing behind it).
    fn field(&self, folder: &str, number: u32) -> HwmonField {
        let file = |what: &str| self.hwmon.text(&format!("{folder}/temp{number}_{what}"));
        HwmonField { number, label: file("label"), input: file("input"), fault: file("fault"), enable: file("enable") }
    }
}

#[cfg(test)]
mod tests;
