//! The disks, the arrays built over them, and what is mounted where: `/sys/block`, the SATA links' speeds, `/proc/self/mounts`, and `lsblk` for a disk's
//! whole model name, where the kernel's own stops at 16 letters ("Samsung SSD 870 ").

use super::Facts;
use super::pci::PciTree;
use super::sys::SysRoot;
use crate::commands::Commands;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// The machine's storage.
pub struct Storage;

impl Storage {
    const BLOCK: &'static str = "/sys/block";
    const MODELS: [&'static str; 5] = ["lsblk", "-J", "-d", "-o", "NAME,MODEL"];
    const TIMEOUT: Duration = Duration::from_secs(4);
    /// Block devices that are no disk: a file, a piece of memory.
    const NO_DISK: [&'static str; 3] = ["loop", "ram", "zram"];
    /// What a mount of another machine's files says it is.
    const NETWORK: [&'static str; 4] = ["nfs", "nfs4", "cifs", "smb3"];
    const SECTOR: u64 = 512;

    /// `{disks: [...], arrays: [...], mounts: [...]}`; each list is empty when the kernel shows nothing of its kind.
    pub fn read(sys: &SysRoot, commands: &dyn Commands) -> Value {
        let models = Self::models(commands);
        let (mut disks, mut arrays) = (Vec::new(), Vec::new());
        for name in sys.names(Self::BLOCK) {
            if Self::NO_DISK.iter().any(|kind| name.starts_with(kind)) {
                continue;
            }
            let Some(real) = sys.real(&format!("{}/{name}", Self::BLOCK)) else {
                continue;
            };
            if real.contains("/virtual/") {
                arrays.push(Self::array(sys, &name, &real));
            } else {
                disks.push(Self::disk(sys, &name, &real, models.get(&name)));
            }
        }
        json!({"disks": disks, "arrays": arrays, "mounts": Self::mounts(sys)})
    }

    /// `{name, model, bus, controller, sizeBytes, rotational, sataGbps, partitions}`: `controller` is the PCI device the disk stands behind, `sataGbps`
    /// the speed its SATA link trained to.
    fn disk(sys: &SysRoot, name: &str, real: &str, model: Option<&String>) -> Value {
        let mut disk = Facts::new();
        disk.put("name", Some(name));
        disk.put("model", model.cloned().or_else(|| sys.text(&format!("{real}/device/model"))));
        disk.put("bus", Some(Self::bus(real)));
        disk.put("controller", PciTree::last_address(real));
        disk.put("sizeBytes", Self::size(sys, real));
        disk.put("rotational", sys.text(&format!("{real}/queue/rotational")).map(|said| said == "1"));
        disk.put("sataGbps", Self::sata_gbps(sys, real));
        disk.put("partitions", Some(json!(Self::partitions(sys, name, real))));
        disk.value()
    }

    /// `{name, kind, level, label, chunkBytes, sizeBytes, members, disks}`: `md` with its RAID level, `dm` (LVM, an encrypted volume) with its name.
    /// `members` are the block devices it is built of, `disks` what lies under them: the disk of a partition, a whole device itself.
    fn array(sys: &SysRoot, name: &str, real: &str) -> Value {
        let level = sys.text(&format!("{real}/md/level"));
        let kind = if level.is_some() {
            "md"
        } else if sys.has(&format!("{real}/dm")) {
            "dm"
        } else {
            "other"
        };
        let members = sys.names(&format!("{real}/slaves"));
        let disks: Vec<String> = members.iter().filter_map(|member| Self::disk_of(sys, real, member)).collect();
        let mut array = Facts::new();
        array.put("name", Some(name));
        array.put("kind", Some(kind));
        array.put("level", level);
        array.put("label", sys.text(&format!("{real}/dm/name")));
        array.put(
            "chunkBytes",
            sys.text(&format!("{real}/md/chunk_size")).and_then(|said| said.parse::<u64>().ok()).filter(|bytes| *bytes > 0),
        );
        array.put("sizeBytes", Self::size(sys, real));
        array.put("members", Some(json!(members)));
        array.put("disks", Some(json!(disks)));
        array.value()
    }

    /// The disk a member lies on: the folder a partition is in, or the member itself when it is a whole device.
    fn disk_of(sys: &SysRoot, array: &str, member: &str) -> Option<String> {
        let real = sys.real(&format!("{array}/slaves/{member}"))?;
        if !sys.has(&format!("{real}/partition")) {
            return Some(member.to_string());
        }
        let (folder, _) = real.rsplit_once('/')?;
        folder.rsplit('/').next().map(str::to_string)
    }

    /// How a disk is attached, read off its real path.
    fn bus(real: &str) -> &'static str {
        const BUSES: [(&str, &str); 5] =
            [("/nvme/", "nvme"), ("/ata", "sata"), ("/usb", "usb"), ("/virtio", "virtio"), ("/mmc", "mmc")];
        BUSES.iter().find(|(mark, _)| real.contains(mark)).map_or("other", |(_, bus)| bus)
    }

    fn size(sys: &SysRoot, real: &str) -> Option<u64> {
        let sectors = sys.text(&format!("{real}/size"))?.parse::<u64>().ok()?;
        (sectors > 0).then(|| sectors * Self::SECTOR)
    }

    /// The SATA link's speed: the `ataN` port in the disk's path is the kernel's `linkN`; "6.0 Gbps" is 6.0, "<unknown>" is not known.
    fn sata_gbps(sys: &SysRoot, real: &str) -> Option<f64> {
        let port = real.split('/').find_map(|part| {
            part.strip_prefix("ata").filter(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
        })?;
        let said = sys.text(&format!("/sys/class/ata_link/link{port}/sata_spd"))?;
        said.split_whitespace().next()?.parse::<f64>().ok().filter(|gbps| *gbps > 0.0)
    }

    fn partitions(sys: &SysRoot, name: &str, real: &str) -> Vec<String> {
        sys.names(real)
            .into_iter()
            .filter(|part| part.starts_with(name) && sys.has(&format!("{real}/{part}/partition")))
            .collect()
    }

    /// `lsblk`'s model of each disk; none without `lsblk`, and the kernel's shorter name stands.
    fn models(commands: &dyn Commands) -> BTreeMap<String, String> {
        let Some(ran) = commands.run(&Self::MODELS, Self::TIMEOUT).ok().filter(|ran| ran.ok()) else {
            return BTreeMap::new();
        };
        let Ok(said) = serde_json::from_str::<Value>(&ran.stdout) else {
            return BTreeMap::new();
        };
        let devices = said.get("blockdevices").and_then(Value::as_array).into_iter().flatten();
        devices
            .filter_map(|device| {
                let name = device.get("name")?.as_str()?;
                let model = device.get("model")?.as_str()?.trim();
                (!model.is_empty()).then(|| (name.to_string(), model.to_string()))
            })
            .collect()
    }

    /// `[{device, path, fstype, network}]`: a disk's partition, an array or another machine's files. A mount waiting to be made (`autofs`) is no mount
    /// yet.
    fn mounts(sys: &SysRoot) -> Vec<Value> {
        let Some(text) = sys.text("/proc/self/mounts") else {
            return Vec::new();
        };
        text.lines().filter_map(Self::mount).collect()
    }

    fn mount(line: &str) -> Option<Value> {
        let mut fields = line.split_whitespace();
        let (source, path, fstype) = (fields.next()?, Self::unescaped(fields.next()?), fields.next()?);
        if let Some(device) = source.strip_prefix("/dev/").filter(|device| !device.starts_with("loop")) {
            return Some(json!({"device": device, "path": path, "fstype": fstype}));
        }
        Self::NETWORK.contains(&fstype).then(|| json!({"device": source, "path": path, "fstype": fstype, "network": true}))
    }

    /// The kernel writes a space in a path as `\040`, a tab as `\011`.
    fn unescaped(path: &str) -> String {
        let mut out = String::with_capacity(path.len());
        let mut rest = path;
        while let Some(at) = rest.find('\\') {
            let (before, after) = rest.split_at(at);
            out.push_str(before);
            let code = after.get(1..4).and_then(|digits| u8::from_str_radix(digits, 8).ok());
            match code {
                Some(byte) => {
                    out.push(char::from(byte));
                    // absent-ok: an escape that ends the path leaves nothing after it.
                    rest = after.get(4..).unwrap_or_default();
                }
                None => {
                    out.push('\\');
                    // absent-ok: a lone backslash at the end leaves nothing after it.
                    rest = after.get(1..).unwrap_or_default();
                }
            }
        }
        out.push_str(rest);
        out
    }
}
