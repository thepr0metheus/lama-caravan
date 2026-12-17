//! The hardware of a machine with two cards as its `/sys` and its tools said it (`tables/hardware.json`, read from a real machine with its names and
//! serial numbers left out), a RAID 1 with a volume over it laid out by hand, and a machine that says nothing.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test stops where it found something wrong")]

use super::*;
use crate::commands::{NoAnswer, Ran};
use crate::tests::TestFolder;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// A case's tools: what each command line answered, `[code, stdout, stderr]`. One it does not name is not installed here.
pub(super) struct CaseTools {
    pub(super) tools: Map<String, Value>,
}

impl Commands for CaseTools {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        let said = self.tools.get(&argv.join(" ")).ok_or(NoAnswer::NotFound)?;
        Ok(Ran {
            code: said[0].as_i64().map(|code| i32::try_from(code).unwrap()),
            stdout: said[1].as_str().unwrap().to_string(),
            stderr: said[2].as_str().unwrap().to_string(),
        })
    }
}

/// A machine's files laid out in a test's folder: the files first, then the links, each link's target made a folder where the table has nothing under it.
struct CaseTree;

impl CaseTree {
    fn lay(root: &Path, files: &Map<String, Value>, links: &Map<String, Value>) {
        for (path, text) in files {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text.as_str().unwrap()).unwrap();
        }
        for (path, target) in links {
            let link = root.join(path);
            let folder = link.parent().unwrap();
            std::fs::create_dir_all(folder).unwrap();
            let target = target.as_str().unwrap();
            let lands = Self::lexical(&folder.join(target));
            if !lands.exists() {
                std::fs::create_dir_all(&lands).unwrap();
            }
            if !link.exists() {
                std::os::unix::fs::symlink(target, &link).unwrap();
            }
        }
    }

    /// `a/b/../c` is `a/c`, written out without asking the disk.
    fn lexical(path: &Path) -> PathBuf {
        let mut out = PathBuf::new();
        for part in path.components() {
            match part {
                Component::ParentDir => {
                    out.pop();
                }
                Component::CurDir => {}
                other => out.push(other),
            }
        }
        out
    }
}

fn table_case() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tables").join("hardware.json");
    let cases: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    cases[0].clone()
}

/// What the two-card machine reads as, laid out in the folder of the test named `test`: tests run side by side, each in a folder of its own.
fn two_cards(test: &str) -> Value {
    let case = table_case();
    let folder = TestFolder::new(&format!("hardware-{test}"));
    CaseTree::lay(&folder.path, case["files"].as_object().unwrap(), case["links"].as_object().unwrap());
    let tools = CaseTools { tools: case["tools"].as_object().unwrap().clone() };
    Hardware::new(&SysRoot::at(folder.path.clone()), &tools).reading(HardwareSystem::Linux, 1_000.0)
}

fn one<'a>(list: &'a Value, key: &str, word: &str) -> &'a Value {
    list.as_array().unwrap().iter().find(|item| item[key] == json!(word)).unwrap_or_else(|| panic!("no {key} {word} in {list}"))
}

#[test]
fn the_board_and_the_processor_are_named_and_a_makers_placeholder_is_not() {
    let read = two_cards("board");
    assert_eq!(
        (read["ok"].clone(), read["system"].clone(), read["takenAt"].clone()),
        (json!(true), json!("linux"), json!(1_000.0))
    );
    let board = &read["board"];
    assert_eq!(board["name"], json!("ROG CROSSHAIR X870E HERO"));
    assert_eq!(board["firmware"], json!({"maker": "American Megatrends Inc.", "version": "2202", "date": "04/09/2026"}));
    assert_eq!(board["system"], json!({"maker": "ASUS"}), "\"System Product Name\" is no product");
    let processor = &read["processor"];
    assert_eq!(processor["model"], json!("AMD Ryzen 7 9700X 8-Core Processor"));
    assert_eq!(
        (processor["sockets"].clone(), processor["cores"].clone(), processor["threads"].clone()),
        (json!(1), json!(8), json!(16))
    );
    assert_eq!(processor["l3Groups"], json!(1), "one die: the one L3 all sixteen threads share");
}

#[test]
fn each_memory_module_says_its_slot_kind_and_speeds_and_no_serial_number_is_read() {
    let read = two_cards("memory");
    let memory = &read["memory"];
    assert_eq!((memory["slots"].clone(), memory["maxBytes"].clone()), (json!(4), json!(274_877_906_944_u64)));
    let modules = memory["modules"].as_array().unwrap();
    assert_eq!(modules.len(), 2);
    assert_eq!(
        modules[0],
        json!({"slot": "DIMM 1", "bank": "P0 CHANNEL A", "sizeBytes": 34_359_738_368_u64, "kind": "DDR5", "speedMts": 4800, "configuredMts": 4800,
               "maker": "Kingston", "part": "KF560C36-32", "ranks": 2, "widthBits": 64})
    );
    assert_eq!(memory["empty"], json!([{"slot": "DIMM 0", "bank": "P0 CHANNEL A"}, {"slot": "DIMM 0", "bank": "P0 CHANNEL B"}]));
    assert!(
        !read.to_string().to_lowercase().contains("serial") && !read.to_string().contains("0A1B2C3D"),
        "the table has serial numbers; the answer has none"
    );
}

#[test]
fn each_pci_device_hangs_from_its_bridge_with_the_link_it_trained_to() {
    let read = two_cards("pci");
    let pci = &read["pci"];
    let card = one(pci, "address", "0000:01:00.0");
    assert_eq!(card["parent"], json!("0000:00:01.1"));
    assert_eq!((card["classCode"].clone(), card["driver"].clone()), (json!("0x030000"), json!("nvidia")));
    assert_eq!(
        (card["vendor"].clone(), card["device"].clone()),
        (json!("NVIDIA Corporation"), json!("GA102 [GeForce RTX 3090]"))
    );
    assert_eq!(card["link"], json!({"gts": 2.5, "width": 8, "maxGts": 16.0, "maxWidth": 16}), "an idle card sits at 2.5 GT/s");
    let port = one(pci, "address", "0000:00:01.1");
    assert_eq!(
        (port.get("parent"), port["link"]["maxGts"].clone(), port["link"]["maxWidth"].clone()),
        (None, json!(32.0), json!(8))
    );
    let mut chain = vec!["0000:09:00.0".to_string()];
    while let Some(parent) = one(pci, "address", chain.last().unwrap()).get("parent") {
        chain.push(parent.as_str().unwrap().to_string());
    }
    assert_eq!(
        chain,
        ["0000:09:00.0", "0000:08:00.0", "0000:07:00.0", "0000:05:08.0", "0000:04:00.0", "0000:00:02.1"],
        "behind two chipsets"
    );
    let host = one(pci, "address", "0000:00:00.0");
    assert_eq!(
        (host.get("device"), host.get("link"), host["vendor"].clone()),
        (None, None, json!("Advanced Micro Devices, Inc. [AMD]"))
    );
}

#[test]
fn the_cards_say_their_generations_and_that_they_reach_each_other_through_the_processor() {
    let read = two_cards("cards");
    let cards = &read["cards"];
    assert_eq!(
        cards["cards"][0],
        json!({"index": "0", "name": "NVIDIA GeForce RTX 3090", "address": "0000:01:00.0", "genNow": 1, "genMax": 4, "widthNow": 8,
               "widthMax": 16, "genCardMax": 4, "genSlotMax": 5})
    );
    assert_eq!(cards["cards"][1]["genMax"], json!(5));
    assert_eq!(cards["peers"], json!([{"cards": ["0", "1"], "path": "PHB", "p2pRead": "NS"}]));
}

#[test]
fn a_raid_0_names_its_members_and_the_disks_under_them() {
    let read = two_cards("raid0");
    let arrays = &read["storage"]["arrays"];
    assert_eq!(
        arrays,
        &json!([{"name": "md127", "kind": "md", "level": "raid0", "chunkBytes": 524_288, "sizeBytes": 999_943_045_120_u64,
                 "members": ["nvme0n1p1", "nvme1n1p1"], "disks": ["nvme0n1", "nvme1n1"]}])
    );
}

#[test]
fn each_disk_says_its_bus_model_and_link_and_mounts_leave_the_waiting_ones_out() {
    let read = two_cards("disks");
    let disks = &read["storage"]["disks"];
    let nvme = one(disks, "name", "nvme1n1");
    assert_eq!((nvme["bus"].clone(), nvme["controller"].clone()), (json!("nvme"), json!("0000:09:00.0")));
    assert_eq!(
        (nvme["model"].clone(), nvme["rotational"].clone(), nvme.get("sataGbps")),
        (json!("Samsung SSD 980 500GB"), json!(false), None)
    );
    let ssd = one(disks, "name", "sda");
    assert_eq!(ssd["model"], json!("Samsung SSD 870 EVO 1TB"), "lsblk's whole name, not the kernel's 16 letters");
    assert_eq!(
        (ssd["bus"].clone(), ssd["sataGbps"].clone(), ssd["partitions"].clone()),
        (json!("sata"), json!(6.0), json!(["sda1", "sda2"]))
    );
    let hdd = one(disks, "name", "sdb");
    assert_eq!((hdd["rotational"].clone(), hdd["sataGbps"].clone()), (json!(true), json!(3.0)));
    let mounts = &read["storage"]["mounts"];
    assert_eq!(one(mounts, "path", "/mnt/nvme"), &json!({"device": "md127", "path": "/mnt/nvme", "fstype": "ext4"}));
    assert!(mounts.as_array().unwrap().iter().all(|mount| mount["fstype"] != json!("autofs")), "a mount not made yet is none");
}

#[test]
fn each_network_card_says_its_link_now_and_the_most_it_takes_and_virtual_ones_are_left_out() {
    let read = two_cards("network");
    let network = &read["network"];
    assert_eq!(
        one(network, "name", "eno1"),
        &json!({"name": "eno1", "controller": "0000:0c:00.0", "speedMbps": 1000, "mostMbps": 2500, "state": "up", "wireless": false})
    );
    assert_eq!(one(network, "name", "enp13s0").get("speedMbps"), None, "no cable is no speed, not -1");
    let names: Vec<&str> = network.as_array().unwrap().iter().map(|nic| nic["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["eno1", "enp13s0"], "bridges, container pairs and the loopback have no device");
}

#[test]
fn a_raid_1_and_a_volume_over_it_name_what_they_are_built_of() {
    let folder = TestFolder::new("hardware-raid1");
    let mut files = Map::new();
    let mut links = Map::new();
    for (letter, port) in [("a", 1), ("b", 2)] {
        let place = format!("pci0000:00/0000:00:17.0/ata{port}/host{port}/target{port}:0:0/{port}:0:0:0/block/sd{letter}");
        links.insert(format!("sys/block/sd{letter}"), json!(format!("../devices/{place}")));
        files.insert(format!("sys/devices/{place}/sd{letter}1/partition"), json!("1\n"));
        links.insert(
            format!("sys/devices/virtual/block/md0/slaves/sd{letter}1"),
            json!(format!("../../../../{place}/sd{letter}1")),
        );
    }
    links.insert("sys/block/md0".to_string(), json!("../devices/virtual/block/md0"));
    files.insert("sys/devices/virtual/block/md0/md/level".to_string(), json!("raid1\n"));
    files.insert("sys/devices/virtual/block/md0/md/chunk_size".to_string(), json!("0\n"));
    links.insert("sys/block/dm-0".to_string(), json!("../devices/virtual/block/dm-0"));
    files.insert("sys/devices/virtual/block/dm-0/dm/name".to_string(), json!("vg-models\n"));
    links.insert("sys/devices/virtual/block/dm-0/slaves/md0".to_string(), json!("../../md0"));
    CaseTree::lay(&folder.path, &files, &links);
    let read = Hardware::new(&SysRoot::at(folder.path.clone()), &crate::tests::NoTools).reading(HardwareSystem::Linux, 0.0);
    let arrays = &read["storage"]["arrays"];
    assert_eq!(
        one(arrays, "name", "md0"),
        &json!({"name": "md0", "kind": "md", "level": "raid1", "members": ["sda1", "sdb1"], "disks": ["sda", "sdb"]})
    );
    assert_eq!(
        one(arrays, "name", "dm-0"),
        &json!({"name": "dm-0", "kind": "dm", "label": "vg-models", "members": ["md0"], "disks": ["md0"]})
    );
    assert_eq!(read["storage"]["disks"].as_array().unwrap().len(), 2);
}

#[test]
fn a_machine_that_says_nothing_reads_as_not_known_and_never_as_zero() {
    let folder = TestFolder::new("hardware-nothing");
    let read = Hardware::new(&SysRoot::at(folder.path.clone()), &crate::tests::NoTools).reading(HardwareSystem::Linux, 5.0);
    assert_eq!(
        read,
        json!({"ok": true, "system": "linux", "takenAt": 5.0, "pci": [], "storage": {"disks": [], "arrays": [], "mounts": []}, "network": []})
    );
}

#[test]
fn another_system_is_refused_in_words() {
    let folder = TestFolder::new("hardware-elsewhere");
    let read = Hardware::new(&SysRoot::at(folder.path.clone()), &crate::tests::NoTools).reading(HardwareSystem::Other, 5.0);
    assert_eq!(
        (read["ok"].clone(), read["error"].clone()),
        (json!(false), json!("the scout reads the hardware on Linux and macOS only"))
    );
}

#[test]
fn the_answer_the_hardware_page_is_tested_on_is_what_the_scout_says() {
    let read = two_cards("answer");
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tables").join("hardware-answer.json");
    let kept: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        read, kept,
        "tables/hardware-answer.json is what the page's pins read (scripts/test_js_hardware_map.py): write it again from this reading when the \
         reading changes on purpose"
    );
}
