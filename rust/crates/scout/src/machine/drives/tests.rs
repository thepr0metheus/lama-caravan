//! Shelf devices, with the same JSON envelopes as busctl and synthetic identities.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixture shape is asserted here")]

use super::*;
use crate::commands::{NoAnswer, Ran};
use crate::tests::TestFolder;
use std::os::unix::fs::symlink;

struct Service;

impl Commands for Service {
    fn run(&self, argv: &[&str], timeout: Duration) -> Result<Ran, NoAnswer> {
        assert!(timeout <= Duration::from_secs(3));
        let reply = if argv.ends_with(&["GetManagedObjects"]) {
            let mut objects = json!({});
            for (disk, id) in [("nvme0n1", "A"), ("nvme1n1", "B"), ("sda", "C")] {
                let path = format!("/drives/{id}");
                objects[format!("/org/freedesktop/UDisks2/block_devices/{disk}")] =
                    json!({"org.freedesktop.UDisks2.Block":{"Drive":{"data":path}}});
                objects[&path] =
                    json!({"org.freedesktop.UDisks2.Drive":{"Model":{"data":"Test"},"Serial":{"data":format!("DEMO-{id}")}}});
                if id == "C" {
                    objects[&path]["org.freedesktop.UDisks2.Drive.Ata"] = json!({"SmartUpdated":{"data":1},"SmartPowerOnSeconds":{"data":7200},"SmartTemperature":{"data":295.15},"SmartNumBadSectors":{"data":0}});
                } else {
                    objects[&path]["org.freedesktop.UDisks2.NVMe.Controller"] = json!({"SmartUpdated":{"data":1},"SmartTemperature":{"data":317},"SmartPowerOnHours":{"data":3},"SmartCriticalWarning":{"data":[]}});
                }
            }
            objects
        } else {
            assert!(argv.ends_with(&["SmartGetAttributes", "a{sv}", "0"]));
            let wear = if argv.contains(&"/drives/A") {
                17
            } else {
                assert!(argv.contains(&"/drives/B"));
                28
            };
            json!({"percent_used":{"data":wear},"avail_spare":{"data":100},"spare_thresh":{"data":10},"media_errors":{"data":0},
                "num_err_log_entries":{"data":1},"unsafe_shutdowns":{"data":2},"wctemp":{"data":355},"cctemp":{"data":358},
                "total_data_written":{"data":115735327232000_u64},"total_data_read":{"data":41647457792000_u64}})
        };
        Ok(Ran { code: Some(0), stdout: json!({"data":[reply]}).to_string(), stderr: String::new() })
    }
}

#[test]
fn disk_health_under_raid_partition_and_plain_disk() {
    let folder = TestFolder::new("smart");
    let root = folder.path.join("sys/class/block");
    let slaves = root.join("md127/slaves");
    std::fs::create_dir_all(&slaves).unwrap();
    for (disk, part) in [("nvme0n1", "nvme0n1p1"), ("nvme0n1", "nvme0n1p2"), ("nvme1n1", "nvme1n1p1")] {
        let path = root.join(disk).join(part);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("partition"), "1").unwrap();
        symlink(&path, slaves.join(part)).unwrap();
        symlink(&path, root.join(part)).unwrap();
    }
    std::fs::create_dir(root.join("sda")).unwrap();
    let sys = SysRoot::at(folder.path.clone());
    let devices = BTreeSet::from(["md127".to_owned(), "sda".to_owned(), "nvme0n1p1".to_owned()]);
    let report = Drives::read(&sys, &Service, &devices);
    let raid = &report["md127"];
    assert_eq!(raid.as_array().unwrap().len(), 2);
    assert_eq!(
        raid[0],
        json!({"name":"nvme0n1","model":"Test","serial":"DEMO-A","percent_used":17,
        "avail_spare":100,"spare_thresh":10,"media_errors":0,"num_err_log_entries":1,"unsafe_shutdowns":2,
        "hours":3,"temperature":317.0,"wctemp":355,"cctemp":358,"total_data_written":115735327232000_u64,
        "total_data_read":41647457792000_u64,"warnings":0})
    );
    assert_eq!(raid[1]["percent_used"], 28);
    assert_eq!(report["nvme0n1p1"], json!([raid[0]]));
    assert_eq!(
        report["sda"],
        json!([{"name":"sda","model":"Test","serial":"DEMO-C","temperature":295.15,"hours":2,"badSectors":0}])
    );
    let absent = Drives::read(&sys, &crate::tests::NoTools, &devices);
    assert_eq!(absent["md127"], json!([{"name":"nvme0n1"},{"name":"nvme1n1"}]));
    let body = crate::report::Report::heartbeat_body(json!({"modelCache":{"disk":{"drives":raid}}}).as_object().unwrap(), "8092");
    assert_eq!(body["modelCache"]["disk"]["drives"], *raid);
}

struct Slow(std::sync::Mutex<std::sync::mpsc::Receiver<()>>);

impl Commands for Slow {
    fn run(&self, _: &[&str], timeout: Duration) -> Result<Ran, NoAnswer> {
        assert!(timeout <= Duration::from_secs(3));
        self.0.lock().unwrap().recv_timeout(timeout).unwrap();
        Err(NoAnswer::TimedOut)
    }
}

#[test]
fn disk_health_reports_do_not_wait_on_a_slow_service() {
    let folder = TestFolder::new("slow-bus");
    let sys = SysRoot::at(folder.path.clone());
    let (release, wait) = std::sync::mpsc::channel();
    let commands: Arc<dyn Commands> = Arc::new(Slow(std::sync::Mutex::new(wait)));
    let mut cache = json!({"disk":{"device":"md127","freeBytes":5}});
    let mut drives = Drives::default();
    drives.update(&mut cache, 1.0, &commands, sys.clone());
    drives.update(&mut cache, 2.0, &commands, sys);
    assert_eq!(cache, json!({"disk":{"device":"md127","freeBytes":5}}));
    release.send(()).unwrap();
    assert_eq!(drives.pending.take().unwrap().join().unwrap(), json!({"md127":[{"name":"md127"}]}));
}
