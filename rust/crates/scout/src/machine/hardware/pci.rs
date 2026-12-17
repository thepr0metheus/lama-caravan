//! Every PCI device and the link it trained to: `/sys/bus/pci/devices`, with `lspci`'s names where it is installed. A device's parent is the bridge it
//! hangs from: a root port of the processor, or a switch of the chipset. What the page draws as "on the processor" and "behind the chipset" is this tree.

use super::Facts;
use super::sys::SysRoot;
use crate::commands::Commands;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

/// The names `lspci` gives a device: its class, its maker and itself.
struct Named {
    class: Option<String>,
    vendor: Option<String>,
    device: Option<String>,
}

/// The PCI tree.
pub struct PciTree;

impl PciTree {
    const DEVICES: &'static str = "/sys/bus/pci/devices";
    const NAMES: [&'static str; 4] = ["lspci", "-mm", "-nn", "-D"];
    const TIMEOUT: Duration = Duration::from_secs(4);

    /// `[{address, parent, classCode, vendorId, deviceId, className, vendor, device, driver, link: {gts, width, maxGts, maxWidth}}]` in address order;
    /// an empty list when the kernel shows no bus. A link's figures are the device's own side: what it trained to now and the most it takes. The most
    /// its slot takes is its parent's own `maxGts` and `maxWidth`.
    pub fn read(sys: &SysRoot, commands: &dyn Commands) -> Value {
        let names = Self::names(commands);
        Value::Array(sys.names(Self::DEVICES).iter().map(|address| Self::device(sys, address, names.get(address))).collect())
    }

    fn device(sys: &SysRoot, address: &str, named: Option<&Named>) -> Value {
        let base = format!("{}/{address}", Self::DEVICES);
        let file = |name: &str| sys.text(&format!("{base}/{name}"));
        let mut device = Facts::new();
        device.put("address", Some(address));
        device.put("parent", sys.real(&base).and_then(|real| Self::parent(&real, address)));
        device.put("classCode", file("class"));
        device.put("vendorId", file("vendor"));
        device.put("deviceId", file("device"));
        if let Some(named) = named {
            device.put("className", named.class.clone());
            device.put("vendor", named.vendor.clone());
            device.put("device", named.device.clone());
        }
        device.put("driver", sys.link_name(&format!("{base}/driver")));
        let mut link = Facts::new();
        link.put("gts", file("current_link_speed").as_deref().and_then(Self::gts));
        link.put("width", file("current_link_width").as_deref().and_then(Self::width));
        link.put("maxGts", file("max_link_speed").as_deref().and_then(Self::gts));
        link.put("maxWidth", file("max_link_width").as_deref().and_then(Self::width));
        device.nest("link", link);
        device.value()
    }

    /// The bridge a device hangs from: the address before its own in its real path. A root port and the processor's own devices hang from none.
    fn parent(real: &str, address: &str) -> Option<String> {
        let addresses: Vec<&str> = real.split('/').filter(|part| Self::is_address(part)).collect();
        let at = addresses.iter().rposition(|part| *part == address)?;
        at.checked_sub(1).and_then(|before| addresses.get(before)).map(|part| (*part).to_string())
    }

    /// The last PCI address in a device's real path: the controller a disk or a network card stands behind.
    pub(super) fn last_address(real: &str) -> Option<String> {
        real.split('/').rev().find(|part| Self::is_address(part)).map(str::to_string)
    }

    /// `0000:01:00.0`: domain, bus, device and function, in hex.
    fn is_address(part: &str) -> bool {
        let hex = |text: &str, length: usize| text.len() == length && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        let mut pieces = part.split(':');
        let (Some(domain), Some(bus), Some(rest), None) = (pieces.next(), pieces.next(), pieces.next(), pieces.next()) else {
            return false;
        };
        let Some((device, function)) = rest.split_once('.') else {
            return false;
        };
        hex(domain, 4) && hex(bus, 2) && hex(device, 2) && hex(function, 1)
    }

    /// "16.0 GT/s PCIe" is 16.0; "Unknown" is not known.
    fn gts(said: &str) -> Option<f64> {
        said.split_whitespace().next()?.parse::<f64>().ok().filter(|speed| *speed > 0.0)
    }

    /// Lanes: a link of none is down, not a link of nothing.
    fn width(said: &str) -> Option<u64> {
        said.parse::<u64>().ok().filter(|lanes| *lanes > 0)
    }

    /// `lspci -mm -nn -D`, by address: `0000:01:00.0 "VGA compatible controller [0300]" "NVIDIA Corporation [10de]" "GA102 [GeForce RTX 3090] [2204]" …`.
    /// No `lspci` is no names: the ids still say what each device is.
    fn names(commands: &dyn Commands) -> BTreeMap<String, Named> {
        let Some(ran) = commands.run(&Self::NAMES, Self::TIMEOUT).ok().filter(|ran| ran.ok()) else {
            return BTreeMap::new();
        };
        ran.stdout.lines().filter_map(Self::named).collect()
    }

    fn named(line: &str) -> Option<(String, Named)> {
        let (address, rest) = line.split_once(' ')?;
        let quoted: Vec<&str> = rest.split('"').skip(1).step_by(2).collect();
        let word = |at: usize| quoted.get(at).and_then(|said| Self::plain(said));
        Some((address.to_string(), Named { class: word(0), vendor: word(1), device: word(2) }))
    }

    /// "NVIDIA Corporation [10de]" is "NVIDIA Corporation". "Device [14d8]" is `lspci`'s word for a device its list does not know: no name.
    fn plain(said: &str) -> Option<String> {
        let name = match said.rsplit_once(" [") {
            Some((name, id)) if id.ends_with(']') => name,
            _ => said,
        };
        let name = name.trim();
        (!name.is_empty() && name != "Device").then(|| name.to_string())
    }
}
