//! The network cards: the link each has now and the most it takes. A card's own word comes through `ethtool` where it is installed. Interfaces with no
//! device of their own (bridges, the pairs of containers, the loopback) are left out.

use super::Facts;
use super::pci::PciTree;
use super::sys::SysRoot;
use crate::commands::Commands;
use serde_json::Value;
use std::time::Duration;

/// The network cards.
pub struct Nics;

impl Nics {
    const NET: &'static str = "/sys/class/net";
    const TIMEOUT: Duration = Duration::from_secs(3);
    const MODES: &'static str = "Supported link modes:";

    /// `[{name, controller, speedMbps, mostMbps, state, wireless}]`: `speedMbps` is the link now, absent with no cable; `mostMbps` is the fastest mode
    /// the card says it takes, absent without `ethtool`.
    pub fn read(sys: &SysRoot, commands: &dyn Commands) -> Value {
        Value::Array(sys.names(Self::NET).iter().filter_map(|name| Self::nic(sys, commands, name)).collect())
    }

    fn nic(sys: &SysRoot, commands: &dyn Commands, name: &str) -> Option<Value> {
        let real = sys.real(&format!("{}/{name}", Self::NET))?;
        if real.contains("/virtual/") || !sys.has(&format!("{real}/device")) {
            return None;
        }
        let mut nic = Facts::new();
        nic.put("name", Some(name));
        nic.put("controller", PciTree::last_address(&real));
        nic.put(
            "speedMbps",
            sys.text(&format!("{real}/speed")).and_then(|said| said.parse::<u64>().ok()).filter(|mbps| *mbps > 0),
        );
        nic.put("mostMbps", Self::most(commands, name));
        nic.put("state", sys.text(&format!("{real}/operstate")));
        nic.put("wireless", Some(sys.has(&format!("{real}/wireless"))));
        Some(nic.value())
    }

    /// The fastest of the link modes `ethtool` lists as supported: `2500baseT/Full` is 2500. No `ethtool`, or no modes listed: not known.
    fn most(commands: &dyn Commands, name: &str) -> Option<u64> {
        let ran = commands.run(&["ethtool", name], Self::TIMEOUT).ok().filter(|ran| ran.ok())?;
        let mut listing = false;
        let mut most = None;
        for line in ran.stdout.lines().map(str::trim) {
            let modes = if let Some(rest) = line.strip_prefix(Self::MODES) {
                listing = true;
                rest
            } else if listing && !line.contains(':') {
                line
            } else {
                listing = false;
                continue;
            };
            let fastest = modes.split_whitespace().filter_map(|mode| mode.split_once("base")?.0.parse::<u64>().ok()).max();
            most = most.max(fastest);
        }
        most
    }
}
