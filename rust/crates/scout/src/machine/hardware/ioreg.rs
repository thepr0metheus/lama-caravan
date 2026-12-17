//! The PCI devices of a Mac as `ioreg -r -c IOPCIDevice -l -w0` prints them: a tree of objects, each an `+-o name@place  <class …>` line with its
//! properties under it. A device's parent is the device it is drawn inside, the bridge it hangs from. Answered in the shape the Linux reading has:
//! the page draws both the same way. A Mac's devices have no bus address: a device is named by its node's name (`wlan`, `lan-1gb`).
//! What the drivers hang under a device names it too: the network interface `en0` is an object somewhere inside `lan-1gb`.

use super::Facts;
use serde_json::Value;

/// One device as the tree gave it.
struct Node {
    name: String,
    parent: Option<String>,
    class: Option<String>,
    vendor: Option<String>,
    device: Option<String>,
    model: Option<String>,
    status: Option<u64>,
    capabilities: Option<u64>,
    /// The `BSD Name`s of the objects inside this device and not inside a device under it: its network interfaces, its disks.
    names: Vec<String>,
}

impl Node {
    fn new(name: String, parent: Option<String>) -> Self {
        Self {
            name,
            parent,
            class: None,
            vendor: None,
            device: None,
            model: None,
            status: None,
            capabilities: None,
            names: Vec::new(),
        }
    }
}

/// The PCI devices read off `ioreg`.
pub struct IoregPci {
    nodes: Vec<Node>,
}

impl IoregPci {
    /// The rates of PCIe's link speed codes, GT/s: 1 is 2.5, 4 is 16.
    const RATES: [f64; 6] = [2.5, 5.0, 8.0, 16.0, 32.0, 64.0];
    /// A link status of all ones: nothing answers there (a Thunderbolt port's bridge with no device behind it).
    const NO_DEVICE: u64 = 0xFFFF;

    pub fn parse(text: &str) -> Self {
        let mut nodes: Vec<Node> = Vec::new();
        // The devices the line now stands inside, by the column of their `+-o`; and the device whose own properties these lines are, if the last
        // object opened is a device: a driver's object under it has properties of the same names (`vendor-id` = "Murata"), and they are not its.
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut current: Option<usize> = None;
        for line in text.lines() {
            if let Some((depth, name, class)) = Self::object(line) {
                open.retain(|(at, _)| *at < depth);
                current = None;
                if class == "IOPCIDevice" {
                    let parent = open.last().and_then(|(_, index)| nodes.get(*index)).map(|node| node.name.clone());
                    nodes.push(Node::new(name, parent));
                    let index = nodes.len() - 1;
                    open.push((depth, index));
                    current = Some(index);
                }
            } else if let Some(name) = Self::bsd_name(line) {
                if let Some(node) = open.last().and_then(|(_, index)| nodes.get_mut(*index)) {
                    node.names.push(name);
                }
            } else if let Some(node) = current.and_then(|index| nodes.get_mut(index)) {
                Self::property(node, line);
            }
        }
        Self { nodes }
    }

    /// `[{address, parent, classCode, vendorId, deviceId, device, link: {gts, width, maxGts, maxWidth}}]` in the tree's order.
    pub fn devices(&self) -> Value {
        Value::Array(self.nodes.iter().map(Self::device).collect())
    }

    /// The device an interface or a disk of this BSD name hangs inside: `en0` is `lan-1gb`'s.
    pub fn holder(&self, name: &str) -> Option<&str> {
        self.nodes.iter().find(|node| node.names.iter().any(|said| said == name)).map(|node| node.name.as_str())
    }

    /// `  | +-o wlan@0  <class IOPCIDevice, …>` is (the column of `+-o`, `wlan`, `IOPCIDevice`).
    fn object(line: &str) -> Option<(usize, String, String)> {
        let depth = line.find("+-o ")?;
        let rest = line.get(depth + 4..)?;
        let (place, tail) = rest.split_once(char::is_whitespace)?;
        let class = tail.trim_start().strip_prefix("<class ")?.split([',', '>']).next()?.trim();
        // absent-ok: a name always comes before its `@place`, so `split` has a first part.
        let name = place.split('@').next().unwrap_or_default();
        Some((depth, name.to_string(), class.to_string()))
    }

    /// A property line, `"key" = value`, as (key, value).
    fn pair(line: &str) -> Option<(&str, &str)> {
        let (key, value) = line.split_once(" = ")?;
        Some((key.trim_start_matches([' ', '|']).trim().trim_matches('"'), value.trim()))
    }

    /// `"BSD Name" = "en1"` at any depth: the name of an interface or a disk some driver hangs under the device.
    fn bsd_name(line: &str) -> Option<String> {
        let (key, value) = Self::pair(line)?;
        (key == "BSD Name").then(|| value.trim_matches('"').to_string()).filter(|name| !name.is_empty())
    }

    fn property(node: &mut Node, line: &str) {
        let Some((key, value)) = Self::pair(line) else {
            return;
        };
        match key {
            "class-code" => node.class = Self::bytes(value).map(|code| format!("0x{:06x}", code & 0x00FF_FFFF)),
            "vendor-id" => node.vendor = Self::bytes(value).map(|id| format!("0x{:04x}", id & 0xFFFF)),
            "device-id" => node.device = Self::bytes(value).map(|id| format!("0x{:04x}", id & 0xFFFF)),
            "model" => node.model = value.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).map(str::to_string),
            "IOPCIExpressLinkStatus" => node.status = value.parse().ok(),
            "IOPCIExpressLinkCapabilities" => node.capabilities = value.parse().ok(),
            _ => {}
        }
    }

    /// `<e4140000>`: the bytes of a little-endian number.
    fn bytes(value: &str) -> Option<u64> {
        let hex = value.strip_prefix('<')?.strip_suffix('>')?;
        if hex.is_empty() || hex.len() % 2 != 0 || hex.len() > 16 {
            return None;
        }
        let mut number = 0_u64;
        for at in (0..hex.len()).step_by(2).rev() {
            number = (number << 8) | u64::from_str_radix(hex.get(at..at + 2)?, 16).ok()?;
        }
        Some(number)
    }

    /// The rate of a link speed code.
    fn rate(code: u64) -> Option<f64> {
        code.checked_sub(1).and_then(|at| Self::RATES.get(usize::try_from(at).ok()?)).copied()
    }

    fn device(node: &Node) -> Value {
        let mut device = Facts::new();
        device.put("address", Some(node.name.clone()));
        device.put("parent", node.parent.clone());
        device.put("classCode", node.class.clone());
        device.put("vendorId", node.vendor.clone());
        device.put("deviceId", node.device.clone());
        device.put("device", node.model.clone());
        let mut link = Facts::new();
        if let Some(status) = node.status.filter(|status| *status != Self::NO_DEVICE) {
            link.put("gts", Self::rate(status & 0xF));
            link.put("width", Some((status >> 4) & 0x3F).filter(|lanes| *lanes > 0));
            if let Some(capabilities) = node.capabilities {
                link.put("maxGts", Self::rate(capabilities & 0xF));
                link.put("maxWidth", Some((capabilities >> 4) & 0x3F).filter(|lanes| *lanes > 0));
            }
        }
        device.nest("link", link);
        device.value()
    }
}
