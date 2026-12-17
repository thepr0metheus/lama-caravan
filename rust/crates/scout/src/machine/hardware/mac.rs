//! A Mac's hardware as `system_profiler`, `sysctl`, `ioreg` and `ifconfig` tell any user: the machine and its firmware, the chip with its cores and
//! graphics cores, the memory the whole chip shares, the PCI devices on the chip's own lanes, the disks and what is mounted from them, the network
//! cards, the Thunderbolt ports. Answered in the Linux reading's shape wherever the two have the same thing, so the page draws both one way.
//! `system_profiler` also says the serial numbers, the machine's UUIDs, the network addresses, the Wi-Fi network it is on and the ones nearby:
//! only the fields named here are put in the answer, and none of those is.

use super::Facts;
use super::ioreg::IoregPci;
use crate::commands::Commands;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// The hardware of a Mac.
pub struct MacHardware;

impl MacHardware {
    pub(super) const PROFILE: [&'static str; 10] = [
        "system_profiler",
        "-json",
        "SPHardwareDataType",
        "SPMemoryDataType",
        "SPNVMeDataType",
        "SPStorageDataType",
        "SPThunderboltDataType",
        "SPEthernetDataType",
        "SPAirPortDataType",
        "SPDisplaysDataType",
    ];
    const PCI: [&'static str; 6] = ["ioreg", "-r", "-c", "IOPCIDevice", "-l", "-w0"];
    const SYSCTL: [&'static str; 6] =
        ["sysctl", "hw.memsize", "hw.physicalcpu", "hw.logicalcpu", "hw.perflevel0.physicalcpu", "hw.perflevel1.physicalcpu"];
    const IFCONFIG: [&'static str; 2] = ["ifconfig", "-a"];
    /// `system_profiler` asks the Wi-Fi and the Thunderbolt controllers: seconds.
    const SLOW: Duration = Duration::from_secs(30);
    const FAST: Duration = Duration::from_secs(5);

    /// The reading's parts into `facts`: board, processor, memory, pci, storage, network, ports; each only where the Mac says it.
    pub fn read(commands: &dyn Commands, facts: &mut Facts) {
        let profile = Self::run(commands, &Self::PROFILE, Self::SLOW).and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let section = |key: &str| -> Vec<Value> {
            // absent-ok: a section `system_profiler` did not give has no items.
            profile.as_ref().and_then(|said| said.get(key)).and_then(Value::as_array).cloned().unwrap_or_default()
        };
        // absent-ok: a tool that said nothing names nothing; each part then says it does not know.
        let sysctl = Self::run(commands, &Self::SYSCTL, Self::FAST).map(|text| Self::sysctl(&text)).unwrap_or_default();
        let pci = Self::run(commands, &Self::PCI, Self::FAST).map(|text| IoregPci::parse(&text));
        // absent-ok: no `ifconfig` is no link said for any card.
        let ifconfig = Self::run(commands, &Self::IFCONFIG, Self::FAST).map(|text| Self::ifconfig(&text)).unwrap_or_default();
        // absent-ok: no hardware overview is no field of it: every one then is left out.
        let hardware = section("SPHardwareDataType").into_iter().next().unwrap_or(Value::Null);
        facts.put("board", Self::board(&hardware));
        facts.put("processor", Self::processor(&hardware, &section("SPDisplaysDataType"), &sysctl));
        facts.put("memory", Self::memory(&section("SPMemoryDataType"), &sysctl, &hardware));
        facts.put("pci", pci.as_ref().map(IoregPci::devices));
        facts.put("storage", Some(Self::storage(&section("SPNVMeDataType"), &section("SPStorageDataType"))));
        facts.put(
            "network",
            Some(Self::network(&section("SPEthernetDataType"), &section("SPAirPortDataType"), pci.as_ref(), &ifconfig)),
        );
        facts.put("ports", Some(Self::ports(&section("SPThunderboltDataType"))));
    }

    /// A tool's standard output, whatever it ended with: `sysctl` names an unknown key on its error stream and still prints the others.
    fn run(commands: &dyn Commands, argv: &[&str], timeout: Duration) -> Option<String> {
        commands.run(argv, timeout).ok().map(|ran| ran.stdout).filter(|out| !out.trim().is_empty())
    }

    fn word(value: &Value, key: &str) -> Option<String> {
        value.get(key).and_then(Value::as_str).map(str::trim).filter(|said| !said.is_empty()).map(str::to_string)
    }

    /// `hw.memsize: 17179869184` lines, by key.
    fn sysctl(text: &str) -> BTreeMap<String, u64> {
        text.lines()
            .filter_map(|line| line.split_once(':'))
            .filter_map(|(key, value)| Some((key.trim().to_string(), value.trim().parse::<u64>().ok()?)))
            .collect()
    }

    fn board(hardware: &Value) -> Option<Value> {
        let mut board = Facts::new();
        board.put("name", Self::word(hardware, "machine_name"));
        board.put("version", Self::word(hardware, "machine_model"));
        let mut firmware = Facts::new();
        firmware.put("version", Self::word(hardware, "boot_rom_version"));
        board.nest("firmware", firmware);
        board.done()
    }

    /// The chip: its name, its performance and efficiency cores, its graphics cores (the graphics are the chip's own).
    fn processor(hardware: &Value, displays: &[Value], sysctl: &BTreeMap<String, u64>) -> Option<Value> {
        let mut processor = Facts::new();
        processor.put("model", Self::word(hardware, "chip_type").or_else(|| Self::word(hardware, "cpu_type")));
        processor.put("cores", sysctl.get("hw.physicalcpu").copied());
        processor.put("threads", sysctl.get("hw.logicalcpu").copied());
        processor.put("performanceCores", sysctl.get("hw.perflevel0.physicalcpu").copied());
        processor.put("efficiencyCores", sysctl.get("hw.perflevel1.physicalcpu").copied());
        let gpu =
            displays.iter().find(|display| display.get("sppci_device_type").and_then(Value::as_str) == Some("spdisplays_gpu"));
        processor.put("gpuCores", gpu.and_then(|gpu| Self::word(gpu, "sppci_cores")).and_then(|cores| cores.parse::<u64>().ok()));
        processor.done()
    }

    /// The memory: on Apple's own chips one memory the processor, the graphics and the neural engine all read, `unified`.
    fn memory(memory: &[Value], sysctl: &BTreeMap<String, u64>, hardware: &Value) -> Option<Value> {
        // absent-ok: no memory section is no field of it.
        let said = memory.first().unwrap_or(&Value::Null);
        let mut facts = Facts::new();
        let apple = Self::word(hardware, "chip_type").is_some_and(|chip| chip.starts_with("Apple "));
        facts.put("unified", apple.then_some(true));
        facts.put("kind", Self::word(said, "dimm_type"));
        facts.put("maker", Self::word(said, "dimm_manufacturer"));
        facts.put("totalBytes", sysctl.get("hw.memsize").copied());
        facts.done()
    }

    /// `{disks, arrays, mounts}`: the NVMe disks with the bus their volumes name (`Apple Fabric` inside the chip, `USB`, `PCI-Express`…).
    fn storage(nvme: &[Value], volumes: &[Value]) -> Value {
        let protocol = |model: &str| {
            volumes
                .iter()
                .filter_map(|volume| volume.get("physical_drive"))
                .find(|drive| drive.get("device_name").and_then(Value::as_str) == Some(model))
                .and_then(|drive| Self::word(drive, "protocol"))
        };
        let mut disks = Vec::new();
        for item in nvme.iter().flat_map(|controller| controller.get("_items").and_then(Value::as_array).into_iter().flatten()) {
            let model = Self::word(item, "device_model");
            let mut disk = Facts::new();
            disk.put("name", Self::word(item, "bsd_name"));
            disk.put("bus", model.as_deref().and_then(protocol).map(|said| Self::bus(&said)));
            disk.put("model", model);
            disk.put("sizeBytes", item.get("size_in_bytes").and_then(Value::as_u64));
            disk.put("rotational", Some(false));
            let partitions: Vec<Value> = item
                .get("volumes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|volume| Self::word(volume, "bsd_name"))
                .map(Value::from)
                .collect();
            disk.put("partitions", Some(Value::Array(partitions)));
            disks.push(disk.value());
        }
        let mounts: Vec<Value> = volumes.iter().filter_map(|volume| Self::mount(volume, &disks)).collect();
        json!({"disks": disks, "arrays": [], "mounts": mounts})
    }

    /// A bus as the page names it: `Apple Fabric` is `fabric`, `PCI-Express` is `pcie`.
    fn bus(protocol: &str) -> String {
        match protocol {
            "Apple Fabric" => "fabric".to_string(),
            "PCI-Express" => "pcie".to_string(),
            other => other.to_lowercase(),
        }
    }

    /// A mounted volume, on the disk whose model its drive names.
    fn mount(volume: &Value, disks: &[Value]) -> Option<Value> {
        let path = Self::word(volume, "mount_point")?;
        let drive = Self::word(volume.get("physical_drive")?, "device_name")?;
        let disk = disks.iter().find(|disk| disk.get("model").and_then(Value::as_str) == Some(drive.as_str()))?;
        let mut mount = Facts::new();
        mount.put("device", disk.get("name").cloned());
        mount.put("path", Some(path));
        mount.put("fstype", Self::word(volume, "file_system"));
        Some(mount.value())
    }

    /// `ifconfig -a`, by interface: the speed its media came up at, and whether it is active.
    fn ifconfig(text: &str) -> BTreeMap<String, (Option<u64>, Option<String>)> {
        let mut interfaces = BTreeMap::new();
        let mut name = String::new();
        for line in text.lines() {
            if !line.starts_with(char::is_whitespace) {
                // absent-ok: `split` always has a first part.
                name = line.split(':').next().unwrap_or_default().to_string();
                interfaces.insert(name.clone(), (None, None));
            } else if let Some(entry) = interfaces.get_mut(&name) {
                let line = line.trim();
                if let Some(media) = line.strip_prefix("media:") {
                    entry.0 = media
                        .split('(')
                        .nth(1)
                        .and_then(|said| said.split("base").next())
                        .and_then(|mbps| mbps.trim().parse().ok());
                } else if let Some(status) = line.strip_prefix("status:") {
                    entry.1 = Some(if status.trim() == "active" { "up" } else { "down" }.to_string());
                }
            }
        }
        interfaces
    }

    /// The network cards: Ethernet and Wi-Fi as `system_profiler` names them, each with the PCI device its interface hangs inside in `ioreg`.
    fn network(
        ethernet: &[Value],
        airport: &[Value],
        pci: Option<&IoregPci>,
        ifconfig: &BTreeMap<String, (Option<u64>, Option<String>)>,
    ) -> Value {
        let holder = |name: &str| pci.and_then(|pci| pci.holder(name)).map(Value::from);
        // absent-ok: an interface `ifconfig` did not list has no link said.
        let link = |name: &str| ifconfig.get(name).cloned().unwrap_or_default();
        let mut nics = Vec::new();
        for card in ethernet {
            let Some(name) = Self::word(card, "spethernet_BSD_Device_Name") else { continue };
            let (speed, state) = link(&name);
            let most =
                Self::word(card, "spethernet_max_link_speed").and_then(|said| said.rsplit('_').next()?.parse::<u64>().ok());
            nics.push(Self::nic(holder(&name), name, speed, most, state, false));
        }
        let wireless = airport
            .iter()
            .flat_map(|section| section.get("spairport_airport_interfaces").and_then(Value::as_array).into_iter().flatten());
        for card in wireless {
            let Some(name) = Self::word(card, "_name") else { continue };
            // A card says its type; an interface that says none is a virtual one (AirDrop's `awdl0`): left out, as the Linux reading leaves them.
            if Self::word(card, "spairport_wireless_card_type").is_none() {
                continue;
            }
            let (speed, state) = link(&name);
            // `ifconfig` says no speed for Wi-Fi: the rate the card is linked at now is its speed. The same block names the network itself,
            // which is not read.
            let rate = card
                .get("spairport_current_network_information")
                .and_then(|now| now.get("spairport_network_rate"))
                .and_then(Value::as_u64);
            nics.push(Self::nic(holder(&name), name, rate.or(speed), None, state, true));
        }
        Value::Array(nics)
    }

    fn nic(
        controller: Option<Value>,
        name: String,
        speed: Option<u64>,
        most: Option<u64>,
        state: Option<String>,
        wireless: bool,
    ) -> Value {
        let mut nic = Facts::new();
        nic.put("name", Some(name));
        nic.put("controller", controller);
        nic.put("speedMbps", speed.filter(|mbps| *mbps > 0));
        nic.put("mostMbps", most.filter(|mbps| *mbps > 0));
        nic.put("state", state);
        nic.put("wireless", Some(wireless));
        nic.value()
    }

    /// The Thunderbolt ports: `[{kind, port, gbps, connected}]`, "Up to 40 Gb/s" being 40.
    fn ports(thunderbolt: &[Value]) -> Value {
        let ports = thunderbolt.iter().filter_map(|bus| {
            let port = bus.get("receptacle_1_tag")?;
            let gbps = Self::word(port, "current_speed_key")
                .and_then(|said| said.split_whitespace().find_map(|word| word.parse::<u64>().ok()));
            let mut said = Facts::new();
            said.put("kind", Some("thunderbolt"));
            said.put("port", Self::word(port, "receptacle_id_key"));
            said.put("gbps", gbps);
            said.put(
                "connected",
                Self::word(port, "receptacle_status_key").map(|status| status != "receptacle_no_devices_connected"),
            );
            Some(said.value())
        });
        let mut list: Vec<Value> = ports.collect();
        list.sort_by_key(|port| port.get("port").and_then(Value::as_str).map(str::to_string));
        Value::Array(list)
    }
}

#[cfg(test)]
mod tests;
