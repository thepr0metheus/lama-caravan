//! The kernel's thermometers read from a tree laid out as `/sys/class/hwmon` lays them: the GPU machine's of 2026-11-30 (issue #340, its measured
//! values and drivers; the machine itself is not touched), a disk's three fields, a chip with nothing to read, a machine without cards.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
use crate::commands::{Commands, NoAnswer, Ran};
use crate::config::ScoutConfig;
use crate::machine::Machine;
use crate::paths::ScoutPaths;
use crate::tests::{HandClock, TestFolder};
use os::clock::Clock;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// A `/sys/class/hwmon` laid out in a test's folder: a folder a chip, its files, and the link to the device it hangs on.
struct HwmonTree {
    folder: TestFolder,
}

impl HwmonTree {
    fn new(test: &str) -> Self {
        let folder = TestFolder::new(&format!("thermometers-{test}"));
        std::fs::create_dir_all(folder.path.join("hwmon")).unwrap();
        Self { folder }
    }

    fn root(&self) -> PathBuf {
        self.folder.path.join("hwmon")
    }

    /// A chip: its `name`, the device its `device` link names (none for a chip of no device), and its files.
    fn chip(&self, folder: &str, name: &str, device: Option<&str>, files: &[(&str, &str)]) -> &Self {
        let chip = self.root().join(folder);
        std::fs::create_dir_all(&chip).unwrap();
        std::fs::write(chip.join("name"), format!("{name}\n")).unwrap();
        if let Some(device) = device {
            std::os::unix::fs::symlink(format!("../../{device}"), chip.join("device")).unwrap();
        }
        for (file, text) in files {
            std::fs::write(chip.join(file), format!("{text}\n")).unwrap();
        }
        self
    }

    /// sierra, the GPU machine as its kernel said it on 2026-11-30: the board's ASUS chip, which says a fan and no temperature; two NVMe disks of three
    /// fields; the processor's Tctl and its die; the PHY of the network controller.
    fn sierra(test: &str) -> Self {
        let tree = Self::new(test);
        tree.chip("hwmon0", "asus", Some("asus-nb-wmi"), &[("fan1_input", "0"), ("pwm1_enable", "2")]);
        tree.chip("hwmon1", "nvme", Some("nvme0"), &Self::disk("48850", "52850"));
        tree.chip("hwmon2", "nvme", Some("nvme1"), &Self::disk("46850", "50850"));
        tree.chip(
            "hwmon3",
            "k10temp",
            Some("0000:00:18.3"),
            &[("temp1_label", "Tctl"), ("temp1_input", "70625"), ("temp3_label", "Tccd1"), ("temp3_input", "68250")],
        );
        tree.chip("hwmon4", "r8169_0_e00:00", Some("r8169-0-e00:00"), &[("temp1_input", "54500"), ("temp1_max", "120000")]);
        tree
    }

    /// An NVMe disk's three fields: the Composite, a sensor equal to it and one offset above it, with the limits beside them.
    fn disk(composite: &'static str, offset: &'static str) -> [(&'static str, &'static str); 8] {
        [
            ("temp1_label", "Composite"),
            ("temp1_input", composite),
            ("temp1_crit", "84850"),
            ("temp2_label", "Sensor 1"),
            ("temp2_input", composite),
            ("temp3_label", "Sensor 2"),
            ("temp3_input", offset),
            ("temp3_max", "65261850"),
        ]
    }

    /// The machine over this tree, its cards as `cards` says them: `None` for a machine without `nvidia-smi`.
    fn machine(&self, cards: Option<&'static str>) -> (Machine, Arc<HandClock>) {
        let config = self.folder.path.join("config.json");
        std::fs::write(&config, "{}").unwrap();
        let config = Arc::new(ScoutConfig::load(&config).unwrap());
        let clock = HandClock::at(1_000);
        let (commands, clocks): (Arc<dyn Commands>, Arc<dyn Clock>) = (Arc::new(Cards(cards)), clock.clone());
        let paths = ScoutPaths {
            root: self.folder.path.clone(),
            server_cells: self.folder.path.join("server-cells"),
            proc_root: self.folder.path.join("proc"),
            meminfo: self.folder.path.join("meminfo"),
            hwmon: self.root(),
            home: self.folder.path.clone(),
        };
        (Machine::on_system(config, commands, clocks, &paths, true), clock)
    }
}

/// `nvidia-smi` of these cards, its lines as the card query answers; nothing else is installed.
struct Cards(Option<&'static str>);

impl Commands for Cards {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        match (self.0, argv) {
            (Some(lines), ["nvidia-smi", query, _]) if query.starts_with("--query-gpu=index,name") => {
                Ok(Ran { code: Some(0), stdout: lines.to_string(), stderr: String::new() })
            }
            _ => Err(NoAnswer::NotFound),
        }
    }
}

const TWO_CARDS: &str = "0, NVIDIA GeForce RTX 3090, 24576, 1024, 23552, 3, 52, 31.50, GPU-a\n\
                         1, NVIDIA GeForce RTX 5090, 32607, 2048, 30559, 0, 49, 22.10, GPU-b\n";

fn sensors(said: &Value) -> Vec<(&str, &str, f64)> {
    said.as_array()
        .unwrap()
        .iter()
        .map(|row| (row["sensor"].as_str().unwrap(), row["part"].as_str().unwrap(), row["tempC"].as_f64().unwrap()))
        .collect()
}

#[test]
fn sierra_s_sensors_are_read_from_its_tree_each_part_once() {
    let tree = HwmonTree::sierra("sierra");
    let (machine, _) = tree.machine(Some(TWO_CARDS));
    assert_eq!(
        sensors(&machine.temperatures()),
        [
            ("k10temp@0000:00:18.3", "processor", 70.6),
            ("gpu@0", "card", 52.0),
            ("gpu@1", "card", 49.0),
            ("nvme@nvme0", "disk", 48.9),
            ("nvme@nvme1", "disk", 46.9),
            ("r8169_0_e00:00@r8169-0-e00:00", "network", 54.5),
        ],
        "the issue's column: a sensor a part, the processor the hottest, the board's chip with no reading not there at all"
    );
}

#[test]
fn a_disk_of_three_fields_is_one_reading_its_composite() {
    let tree = HwmonTree::new("disk");
    tree.chip("hwmon1", "nvme", Some("nvme0"), &HwmonTree::disk("40850", "44850"));
    let chips = Thermometers::new(&SysRoot::at(tree.root())).chips();
    assert_eq!(chips[0].fields.len(), 3, "the kernel's three fields are read");
    let (machine, _) = tree.machine(None);
    assert_eq!(
        sensors(&machine.temperatures()),
        [("nvme@nvme0", "disk", 40.9)],
        "negative: neither Sensor 1 nor Sensor 2 is a disk"
    );
}

#[test]
fn a_sensor_with_nothing_to_read_is_no_reading_and_no_zero() {
    let tree = HwmonTree::new("nothing");
    tree.chip("hwmon0", "asus", Some("asus-nb-wmi"), &[("fan1_input", "0")]);
    // An empty file is what a field the kernel would not read leaves to a reader here; the one beside it says the driver knows it broken.
    tree.chip("hwmon1", "acpitz", Some("LNXTHERM:00"), &[("temp1_input", "")]);
    tree.chip("hwmon2", "spd5118", Some("1-0050"), &[("temp1_input", "38000"), ("temp1_fault", "1")]);
    let chips = Thermometers::new(&SysRoot::at(tree.root())).chips();
    assert_eq!(chips[1].fields[0].input, None, "an empty file says nothing");
    let (machine, _) = tree.machine(None);
    assert_eq!(machine.temperatures(), json!([]), "negative: no row, and no 0 degrees, for a chip that read nothing");
}

#[test]
fn a_machine_without_cards_says_its_kernel_s_sensors_alone() {
    let tree = HwmonTree::new("no-cards");
    tree.chip("hwmon3", "k10temp", Some("0000:00:18.3"), &[("temp1_label", "Tctl"), ("temp1_input", "45125")]);
    let (machine, _) = tree.machine(None);
    assert_eq!(sensors(&machine.temperatures()), [("k10temp@0000:00:18.3", "processor", 45.1)]);
    // A Mac: no hwmon folder, no `nvidia-smi`.
    let mac = HwmonTree::new("mac");
    std::fs::remove_dir_all(mac.root()).unwrap();
    assert_eq!(mac.machine(None).0.temperatures(), json!([]), "nothing read is an empty list");
}

#[test]
fn the_reader_takes_fields_by_number_and_skips_a_chip_of_no_name() {
    let tree = HwmonTree::new("reader");
    tree.chip(
        "hwmon5",
        "nct6798",
        Some("nct6775.656"),
        &[("temp10_input", "40000"), ("temp2_input", "35000"), ("temp2_label", "CPUTIN"), ("temp1_type", "4")],
    );
    tree.chip("hwmon6", "acpitz", None, &[("temp1_input", "27800")]);
    let nameless = tree.root().join("hwmon7");
    std::fs::create_dir_all(&nameless).unwrap();
    std::fs::write(nameless.join("temp1_input"), "99000\n").unwrap();
    let chips = Thermometers::new(&SysRoot::at(tree.root())).chips();
    let names: Vec<(&str, Option<&str>)> = chips.iter().map(|chip| (chip.name.as_str(), chip.device.as_deref())).collect();
    assert_eq!(names, [("nct6798", Some("nct6775.656")), ("acpitz", None)], "negative: a chip that says no name is not read");
    let numbers: Vec<u32> = chips[0].fields.iter().map(|field| field.number).collect();
    assert_eq!(numbers, [2, 10], "temp2 before temp10, and temp1_type is no field");
    assert_eq!(chips[0].fields[0].label.as_deref(), Some("CPUTIN"));
}

#[test]
fn a_look_is_kept_ten_seconds() {
    let tree = HwmonTree::new("kept");
    tree.chip("hwmon3", "k10temp", Some("0000:00:18.3"), &[("temp1_input", "45000")]);
    let (machine, clock) = tree.machine(None);
    assert_eq!(sensors(&machine.temperatures())[0].2, 45.0);
    std::fs::write(tree.root().join("hwmon3/temp1_input"), "47000\n").unwrap();
    clock.pass(9);
    assert_eq!(sensors(&machine.temperatures())[0].2, 45.0, "a board's poll within the ten seconds does not ask the disks again");
    clock.pass(1);
    assert_eq!(sensors(&machine.temperatures())[0].2, 47.0);
}

/// Issue #371: an empty list says why, in the scout's word; a list that reads says none. On Linux the word is whether the kernel shows its
/// folder: a folder with nothing to read is a machine with no sensor, no folder is nothing to read from — two facts, two words. What a Mac
/// and another system say is `rules::TemperaturesUnread`'s table (`contract/machine_temperatures.json`), the same on every machine a test runs on.
#[test]
fn an_empty_list_says_why_and_a_list_that_reads_says_nothing() {
    assert_eq!(HwmonTree::sierra("why-reads").machine(None).0.temperatures_unread(), None, "negative: sensors read, no reason");
    let empty = HwmonTree::new("why-empty");
    assert_eq!(empty.machine(None).0.temperatures_unread(), Some("no-sensors"), "the folder is there, nothing in it reads");
    let gone = HwmonTree::new("why-gone");
    std::fs::remove_dir_all(gone.root()).unwrap();
    assert_eq!(
        gone.machine(None).0.temperatures_unread(),
        Some("no-hwmon"),
        "no folder to read from is not a machine with no sensor"
    );
}
