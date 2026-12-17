//! The hardware of a Mac mini with Apple M1 as its tools said it (`tables/hardware-mac.json`, read from a real one: its serial numbers, UUIDs,
//! network addresses and the Wi-Fi networks around it left out, and fake ones put back so the answer can be seen to carry none), and a Mac that
//! says nothing.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test stops where it found something wrong")]

use super::super::tests::CaseTools;
use super::super::{Hardware, HardwareSystem, SysRoot};
use super::MacHardware;
use crate::tests::TestFolder;
use serde_json::{Map, Value, json};
use std::path::PathBuf;

fn mac_mini(test: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tables").join("hardware-mac.json");
    let cases: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let tools = CaseTools { tools: cases[0]["tools"].as_object().unwrap().clone() };
    // A Mac's reading asks its tools alone: the root is an empty folder, so nothing of this machine's own files can come in.
    let folder = TestFolder::new(&format!("hardware-mac-{test}"));
    Hardware::new(&SysRoot::at(folder.path.clone()), &tools).reading(HardwareSystem::Mac, 2_000.0)
}

fn one<'a>(list: &'a Value, key: &str, word: &str) -> &'a Value {
    list.as_array().unwrap().iter().find(|item| item[key] == json!(word)).unwrap_or_else(|| panic!("no {key} {word} in {list}"))
}

#[test]
fn a_mac_says_its_chip_its_cores_and_the_memory_the_whole_chip_shares() {
    let read = mac_mini("chip");
    assert_eq!(
        (read["ok"].clone(), read["system"].clone(), read["takenAt"].clone()),
        (json!(true), json!("macos"), json!(2_000.0))
    );
    assert_eq!(read["board"], json!({"name": "Mac mini", "version": "Macmini9,1", "firmware": {"version": "20457.41.3"}}));
    assert_eq!(
        read["processor"],
        json!({"model": "Apple M1", "cores": 8, "threads": 8, "performanceCores": 4, "efficiencyCores": 4, "gpuCores": 8})
    );
    assert_eq!(read["memory"], json!({"unified": true, "kind": "LPDDR4", "maker": "Hynix", "totalBytes": 17_179_869_184_u64}));
    assert_eq!(read.get("cards"), None, "the graphics are the chip's own: no card of its own");
}

#[test]
fn a_mac_s_pci_devices_hang_from_the_chip_s_bridges_with_their_links() {
    let read = mac_mini("pci");
    let pci = &read["pci"];
    let wlan = one(pci, "address", "wlan");
    assert_eq!((wlan["parent"].clone(), wlan["classCode"].clone()), (json!("pci-bridge0"), json!("0x028000")));
    assert_eq!(
        (wlan["vendorId"].clone(), wlan["deviceId"].clone()),
        (json!("0x14e4"), json!("0x4425")),
        "a driver's own vendor-id under it does not leak in"
    );
    assert_eq!(wlan["link"], json!({"gts": 5.0, "width": 1, "maxGts": 5.0, "maxWidth": 1}));
    let lan = one(pci, "address", "lan-1gb");
    assert_eq!((lan["device"].clone(), lan["parent"].clone()), (json!("Broadcom 57762-A0"), json!("pci-bridge2")));
    assert_eq!(lan["link"], json!({"gts": 2.5, "width": 1, "maxGts": 2.5, "maxWidth": 1}));
    assert_eq!(one(pci, "address", "pcie-xhci")["classCode"], json!("0x0c0330"));
    let bridge = one(pci, "address", "pci-bridge0");
    assert_eq!(
        (bridge.get("parent"), bridge["link"]["maxGts"].clone(), bridge["link"]["maxWidth"].clone()),
        (None, json!(16.0), json!(1))
    );
    assert_eq!(
        one(pci, "address", "pcic0-bridge").get("link"),
        None,
        "a Thunderbolt bridge with nothing behind it has no link, not a link of 65535"
    );
}

#[test]
fn a_mac_s_disk_network_and_ports_and_none_of_its_secrets() {
    let read = mac_mini("disks");
    assert_eq!(
        read["storage"]["disks"],
        json!([{"name": "disk0", "bus": "fabric", "model": "APPLE SSD AP0256Q", "sizeBytes": 251_000_193_024_u64, "rotational": false,
                "partitions": ["disk0s1", "disk0s2", "disk0s3"]}])
    );
    assert_eq!(one(&read["storage"]["mounts"], "path", "/"), &json!({"device": "disk0", "path": "/", "fstype": "APFS"}));
    let network = &read["network"];
    assert_eq!(
        one(network, "name", "en0"),
        &json!({"name": "en0", "controller": "lan-1gb", "speedMbps": 1000, "mostMbps": 1000, "state": "up", "wireless": false})
    );
    assert_eq!(one(network, "name", "en1"), &json!({"name": "en1", "controller": "wlan", "state": "down", "wireless": true}));
    assert_eq!(
        read["ports"],
        json!([{"kind": "thunderbolt", "port": "1", "gbps": 40, "connected": false}, {"kind": "thunderbolt", "port": "2", "gbps": 40, "connected": false}])
    );
    let said = read.to_string();
    assert!(
        !said.contains("FAKE") && !said.to_lowercase().contains("serial") && !said.contains("fa:ke"),
        "the table holds fake secrets; the answer none"
    );
}

#[test]
fn a_wifi_card_is_the_device_its_interface_hangs_inside_and_says_its_rate_but_not_its_network() {
    // Bluetooth comes first and is a "network controller" by its class code as well; the interface `en1` hangs inside `wlan`, two drivers down.
    let tree = "\
+-o pci-bridge0@0  <class IOPCIDevice, id 0x1>
  |   \"class-code\" = <00040600>
  +-o IOPP  <class ApplePCIEHostBridge, id 0x2>
    +-o bluetooth-pcie@0,1  <class IOPCIDevice, id 0x3>
    |   \"class-code\" = <00800200>
    +-o wlan@0  <class IOPCIDevice, id 0x4>
      |   \"class-code\" = <00800200>
      +-o AppleBCMWLANCore  <class IOUserService, id 0x5>
        +-o en1  <class IOSkywalkLegacyEthernetInterface, id 0x6>
          |   \"BSD Name\" = \"en1\"
";
    // The card is linked at 866 Mbit/s on a network whose name the answer must not carry; AirDrop's `awdl0` says no card type: it is virtual.
    let wifi = json!({"_name": "en1", "spairport_wireless_card_type": "spairport_wireless_card_type_wifi (0x14E4, 0x4378)",
                      "spairport_current_network_information": {"_name": "FAKE-NETWORK-NAME", "spairport_network_rate": 866}});
    let profile = json!({"SPAirPortDataType": [{"spairport_airport_interfaces": [wifi, {"_name": "awdl0"}]}]}).to_string();
    let mut tools = Map::new();
    tools.insert(MacHardware::PROFILE.join(" "), json!([0, profile, ""]));
    tools.insert("ioreg -r -c IOPCIDevice -l -w0".to_string(), json!([0, tree, ""]));
    let folder = TestFolder::new("hardware-mac-wifi");
    let read = Hardware::new(&SysRoot::at(folder.path.clone()), &CaseTools { tools }).reading(HardwareSystem::Mac, 4.0);
    assert_eq!(read["network"], json!([{"name": "en1", "controller": "wlan", "speedMbps": 866, "wireless": true}]));
    assert!(!read.to_string().contains("FAKE-NETWORK-NAME"), "the network the card is on is not the machine's hardware");
}

#[test]
fn a_mac_that_says_nothing_reads_as_not_known() {
    let folder = TestFolder::new("hardware-mac-nothing");
    let read = Hardware::new(&SysRoot::at(folder.path.clone()), &crate::tests::NoTools).reading(HardwareSystem::Mac, 3.0);
    assert_eq!(
        read,
        json!({"ok": true, "system": "macos", "takenAt": 3.0, "storage": {"disks": [], "arrays": [], "mounts": []}, "network": [], "ports": []})
    );
}

#[test]
fn the_mac_answer_the_hardware_page_is_tested_on_is_what_the_scout_says() {
    let read = mac_mini("answer");
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tables").join("hardware-mac-answer.json");
    if std::env::var_os("CARAVAN_WRITE_HARDWARE_ANSWER").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&read).unwrap() + "\n").unwrap();
    }
    let kept: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        read, kept,
        "tables/hardware-mac-answer.json is what the page's pins read: CARAVAN_WRITE_HARDWARE_ANSWER=1 writes it again"
    );
}
