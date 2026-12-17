//! The measurement laid out on a machine with a RAID 0, a SATA disk, a root disk and a NAS mount; the job that runs its steps in turn and
//! stops when the machine gets busy; each gauge on what a test can hold: a file, a few megabytes of memory, a stand-in controller.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test stops where it found something wrong")]

use super::card::CardCopy;
use super::disk::DiskRead;
use super::memory::MemoryCopy;
use super::network::{NetworkPull, RouteTo};
use super::plan::{Devices, MeasurePlan, Tools};
use super::*;
use crate::commands::{Commands, NoAnswer, Ran};
use crate::http_client::HttpClient;
use crate::own_release::Running;
use crate::scout::Scout;
use crate::tests::{NoTools, StandIn, TestFolder};
use os::clock::Clock;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// A clock that goes on by `step` each time it is read: a gauge's loop ends after a known number of looks, whatever the machine's speed.
struct TickingClock {
    micros: AtomicU64,
    step: u64,
}

impl TickingClock {
    fn by(seconds: f64) -> Arc<dyn Clock> {
        Arc::new(Self { micros: AtomicU64::new(1_000_000), step: (seconds * 1e6) as u64 })
    }
}

impl Clock for TickingClock {
    fn epoch(&self) -> f64 {
        self.micros.fetch_add(self.step, Ordering::SeqCst) as f64 / 1e6
    }

    fn monotonic(&self) -> f64 {
        self.epoch()
    }

    fn thread_cpu(&self) -> Option<f64> {
        None
    }
}

/// File systems by the start of a path, the longest start winning: a test's own mounts.
struct HandDevices(Vec<(&'static str, u64)>);

impl Devices for HandDevices {
    fn of(&self, path: &Path) -> Option<u64> {
        let text = path.to_string_lossy();
        self.0.iter().filter(|(start, _)| text.starts_with(start)).max_by_key(|(start, _)| start.len()).map(|(_, device)| *device)
    }
}

const GB: u64 = 1_000_000_000;

fn machine() -> Value {
    json!({"ok": true, "storage": {
        "disks": [
            {"name": "nvme0n1", "bus": "nvme", "partitions": []},
            {"name": "nvme1n1", "bus": "nvme", "partitions": []},
            {"name": "nvme2n1", "bus": "nvme", "partitions": ["nvme2n1p1", "nvme2n1p2"]},
            {"name": "sda", "bus": "sata", "partitions": ["sda1"]},
            {"name": "sdb", "bus": "sata", "partitions": ["sdb1"]},
            {"name": "sdc", "bus": "sata", "partitions": ["sdc1"]}
        ],
        "arrays": [{"name": "md127", "kind": "md", "level": "raid0", "disks": ["nvme0n1", "nvme1n1"]}],
        "mounts": [
            {"device": "md127", "path": "/mnt/fast", "fstype": "ext4"},
            {"device": "nvme2n1p2", "path": "/", "fstype": "ext4"},
            {"device": "nvme2n1p1", "path": "/boot/efi", "fstype": "vfat"},
            {"device": "sda1", "path": "/data", "fstype": "ext4"},
            {"device": "sdc1", "path": "/backup", "fstype": "ext4"}
        ]
    }})
}

fn files() -> Vec<(PathBuf, u64)> {
    [
        ("/mnt/fast/models/big.gguf", 30 * GB),
        ("/mnt/fast/models/small.gguf", 100_000_000),
        ("/data/cache/m.gguf", 5 * GB),
        ("/data/cache/n.gguf.part", 40 * GB),
        ("/home/u/.llama-model-cache/x.gguf", GB),
        ("/mnt/nas/huge.gguf", 80 * GB),
    ]
    .into_iter()
    .map(|(path, size)| (PathBuf::from(path), size))
    .collect()
}

fn devices() -> HandDevices {
    HandDevices(vec![("/", 30), ("/mnt/fast", 10), ("/data", 20), ("/backup", 40), ("/boot/efi", 31), ("/mnt/nas", 99)])
}

fn tools(card_gauge: Option<&str>) -> Tools {
    Tools {
        clock: TickingClock::by(0.1),
        http: Arc::new(HttpClient::new()),
        commands: Arc::new(NoTools),
        card_gauge: card_gauge.map(PathBuf::from),
    }
}

fn laid_out_on(hardware: &Value, controller: &str, card_gauge: Option<&str>) -> Vec<(Value, Result<(), String>)> {
    let plan = MeasurePlan { hardware, files: files(), controller: controller.to_string(), token: "t".to_string(), threads: 8 };
    plan.steps(&devices(), &tools(card_gauge))
        .into_iter()
        .map(|step| (Value::Object(step.said), step.gauge.map(|_| ())))
        .collect()
}

fn laid_out(controller: &str) -> Vec<(Value, Result<(), String>)> {
    laid_out_on(&machine(), controller, None)
}

#[test]
fn each_mounted_disk_and_array_is_read_by_the_biggest_model_file_on_its_own_file_system() {
    let steps = laid_out("https://controller.example/");
    assert_eq!(
        steps,
        vec![
            (json!({"kind": "disk", "seconds": 5.0, "target": "md127", "mount": "/mnt/fast", "fileBytes": 30 * GB}), Ok(())),
            (json!({"kind": "disk", "seconds": 5.0, "target": "nvme2n1", "mount": "/", "fileBytes": GB}), Ok(())),
            (json!({"kind": "disk", "seconds": 5.0, "target": "sda", "mount": "/data", "fileBytes": 5 * GB}), Ok(())),
            (
                json!({"kind": "disk", "seconds": 5.0, "target": "sdc", "mount": "/backup"}),
                Err("no model file of the scout's lies on it: nothing of its own to read".to_string())
            ),
            (json!({"kind": "memory", "seconds": 2.0, "threads": 8}), Ok(())),
            (json!({"kind": "network", "seconds": 5.0}), Ok(())),
        ],
        "the members of the RAID 0 are read as their array; sdb is mounted nowhere; a file on the NAS is no file of the root disk; a \
         download not finished and a file too small to stream are no files to measure by"
    );
}

#[test]
fn a_scout_with_no_controller_says_so_in_place_of_the_network() {
    let steps = laid_out("");
    assert_eq!(
        steps.last().unwrap(),
        &(json!({"kind": "network", "seconds": 5.0}), Err("this scout has no controller to pull from".to_string()))
    );
}

/// A gauge that reads what the test says.
struct Fixed(Result<Reading, String>);

impl Gauge for Fixed {
    fn read(&self) -> Result<Reading, String> {
        self.0.clone()
    }
}

/// A gauge that breaks off.
struct Broken;

impl Gauge for Broken {
    fn read(&self) -> Result<Reading, String> {
        panic!("a defect inside a gauge");
    }
}

/// A gauge that reads once the test lets it.
struct Held(Mutex<mpsc::Receiver<()>>);

impl Gauge for Held {
    fn read(&self) -> Result<Reading, String> {
        self.0.lock().unwrap().recv().map_err(|error| error.to_string())?;
        Ok(Reading::new(GB, 1.0))
    }
}

fn step(kind: &str, gauge: Result<Box<dyn Gauge>, String>) -> Step {
    let mut said = serde_json::Map::new();
    said.insert("kind".to_string(), json!(kind));
    Step::new(said, gauge)
}

fn measure() -> HardwareMeasure {
    HardwareMeasure::new(
        TickingClock::by(1.0),
        Arc::new(HttpClient::new()),
        Arc::new(NoTools),
        PathBuf::from("/nowhere/card-bandwidth"),
    )
}

fn quiet() -> Quiet {
    Arc::new(|| None)
}

fn finished(job: &HardwareMeasure) -> Value {
    for _ in 0..500 {
        let status = job.status();
        if status["state"] == json!("done") {
            return status;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the measurement never ended: {}", job.status());
}

#[test]
fn the_steps_run_in_turn_and_one_that_cannot_measure_says_why() {
    let job = measure();
    assert_eq!(job.status(), json!({"ok": true, "state": "idle", "steps": []}));
    let steps = vec![
        step("disk", Ok(Box::new(Fixed(Ok(Reading::new(5 * GB, 1.0)))))),
        step("disk", Err("nothing of its own to read".to_string())),
        step("disk", Ok(Box::new(Fixed(Err("its file system reads only through the cache: no".to_string()))))),
        step("memory", Ok(Box::new(Broken))),
    ];
    job.begin(steps, quiet()).unwrap();
    let done = finished(&job);
    assert!(done["startedAt"].as_f64().is_some() && done["finishedAt"].as_f64() > done["startedAt"].as_f64());
    assert_eq!(
        done["steps"],
        json!([
            {"kind": "disk", "state": "done", "bytes": 5 * GB, "took": 1.0, "gbs": 5.0},
            {"kind": "disk", "state": "skipped", "reason": "nothing of its own to read"},
            {"kind": "disk", "state": "skipped", "reason": "its file system reads only through the cache: no"},
            {"kind": "memory", "state": "skipped", "reason": "its gauge broke off"}
        ]),
        "a gauge that broke off is a step skipped, and the measurement still ends"
    );
}

#[test]
fn a_busy_machine_is_refused_and_one_that_gets_busy_skips_what_is_left() {
    let job = measure();
    let refused = job.begin(
        vec![step("memory", Ok(Box::new(Fixed(Ok(Reading::new(GB, 1.0))))))],
        Arc::new(|| Some("a request is being answered".to_string())),
    );
    let error = refused.err().unwrap();
    assert_eq!(
        (error.status, error.message.as_str()),
        (409, "the machine is busy: a request is being answered. Measure it once it is quiet")
    );
    assert_eq!(job.status()["state"], json!("idle"), "a refusal starts nothing");
    // Asked at the start, then before each step: quiet twice, then a request came in.
    let looks = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&looks);
    let getting_busy: Quiet =
        Arc::new(move || (counted.fetch_add(1, Ordering::SeqCst) >= 2).then(|| "a request is being answered".to_string()));
    let fixed = || -> Result<Box<dyn Gauge>, String> { Ok(Box::new(Fixed(Ok(Reading::new(GB, 1.0))))) };
    job.begin(vec![step("disk", fixed()), step("memory", fixed()), step("network", fixed())], getting_busy).unwrap();
    let busy = "the machine got busy: a request is being answered";
    assert_eq!(
        finished(&job)["steps"],
        json!([
            {"kind": "disk", "state": "done", "bytes": GB, "took": 1.0, "gbs": 1.0},
            {"kind": "memory", "state": "skipped", "reason": busy},
            {"kind": "network", "state": "skipped", "reason": busy}
        ])
    );
}

#[test]
fn one_measurement_at_a_time() {
    let job = measure();
    let (release, wait) = mpsc::channel();
    job.begin(vec![step("disk", Ok(Box::new(Held(Mutex::new(wait)))))], quiet()).unwrap();
    assert_eq!(job.status()["state"], json!("running"));
    let second = job.begin(vec![step("memory", Ok(Box::new(Broken)))], quiet()).err().unwrap();
    assert_eq!((second.status, second.message.as_str()), (409, "a measurement runs already: wait for its end"));
    release.send(()).unwrap();
    assert_eq!(finished(&job)["steps"], json!([{"kind": "disk", "state": "done", "bytes": GB, "took": 1.0, "gbs": 1.0}]));
}

#[test]
fn a_disk_is_read_past_the_cache_round_to_its_start_again() {
    let folder = TestFolder::new("measure-disk");
    let file = folder.path.join("model.gguf");
    std::fs::write(&file, vec![7_u8; 3 << 20]).unwrap();
    let empty = folder.path.join("empty.gguf");
    std::fs::write(&empty, b"").unwrap();
    match DiskRead::new(file, 1.0, TickingClock::by(0.05)).read() {
        // Each read moved the file's 3 MiB, then an end of file sent it round: more than the file in all, whatever the disk's speed.
        Ok(reading) => {
            assert!(reading.bytes > 3 << 20 && reading.bytes.is_multiple_of(3 << 20), "{reading:?}");
            assert!(reading.took >= 1.0 && reading.gbs().is_some());
            assert_eq!(DiskRead::new(empty, 1.0, TickingClock::by(0.05)).read(), Err("its file is empty".to_string()));
        }
        // A file system that takes no read past the cache (tmpfs) says so: a reading through the cache would be the memory's.
        Err(words) => assert!(words.starts_with("its file system reads only through the cache"), "{words}"),
    }
}

#[test]
fn the_memory_is_copied_by_every_thread_and_both_sides_of_a_copy_count() {
    let reading = MemoryCopy::new(2, 1.0, TickingClock::by(0.25)).sized(8 << 20).read().unwrap();
    let copy = 2 * (4_u64 << 20);
    assert!(
        reading.bytes >= 2 * copy && reading.bytes.is_multiple_of(copy),
        "two threads, each a few copies of 4 MiB read and written: {reading:?}"
    );
    assert!(reading.took >= 1.0 && reading.gbs().is_some());
}

#[test]
fn the_network_pulls_from_the_controller_with_the_fleet_token_until_the_stream_ends() {
    let body = vec![1_u8; 3_000_000];
    let controller = StandIn::serving(move |_| StandIn::answer("200 OK", &body));
    let url = format!("{}/api/fleet/speed?seconds=7", controller.address());
    let pull = NetworkPull::new(
        url,
        "fleet-secret".to_string(),
        5.0,
        Arc::new(HttpClient::new()),
        Arc::new(NoTools),
        TickingClock::by(0.001),
    );
    let reading = pull.read().unwrap();
    assert_eq!(
        (reading.bytes, reading.said.get("interface")),
        (3_000_000, None),
        "no routing table here: no card named, never a guess"
    );
    let head = &controller.asked()[0];
    assert!(head.starts_with("GET /api/fleet/speed?seconds=7 ") && head.contains("X-Caravan-Token: fleet-secret"), "{head}");
}

#[test]
fn a_controller_that_refuses_is_a_step_skipped_with_its_words() {
    let controller = StandIn::serving(|_| StandIn::answer("401 Unauthorized", b"{\"error\": \"fleet token required\"}"));
    let pull = NetworkPull::new(
        format!("{}/api/fleet/speed?seconds=7", controller.address()),
        String::new(),
        5.0,
        Arc::new(HttpClient::new()),
        Arc::new(NoTools),
        TickingClock::by(0.001),
    );
    let words = pull.read().err().unwrap();
    assert!(words.starts_with("the controller did not send:") && words.contains("401"), "{words}");
}

#[test]
fn the_card_the_way_leaves_by_is_read_off_the_routing_table() {
    assert_eq!(RouteTo::of_ip("10.0.2.10 via 10.0.3.1 dev eno1 src 10.0.3.20 uid 1000 \\    cache "), Some("eno1".to_string()));
    let mac = "   route to: 10.0.2.10\ndestination: default\n       mask: default\n    gateway: 10.0.3.1\n  interface: en0\n      flags: <UP,GATEWAY,DONE,STATIC,PRCLONING>\n";
    assert_eq!(RouteTo::of_route(mac), Some("en0".to_string()));
    assert_eq!(
        (RouteTo::of_ip(""), RouteTo::of_ip("unreachable 10.0.0.1"), RouteTo::of_route("  interface: \n")),
        (None, None, None)
    );
}

#[test]
fn what_keeps_a_machine_from_being_measured_is_said_requests_first() {
    let running =
        |work: &[&str], entry| Running { work: work.iter().map(|words| words.to_string()).collect(), connections: 4, entry };
    assert_eq!(
        Scout::busy_words(&running(&[], 0)),
        None,
        "the controller's own calls are no reason: connections are not requests"
    );
    assert_eq!(
        Scout::busy_words(&running(&["c22001 is loading", "the llama.cpp build runs"], 0)),
        Some("c22001 is loading".to_string())
    );
    assert_eq!(Scout::busy_words(&running(&["the llama.cpp build runs"], 1)), Some("a request is being answered".to_string()));
    assert_eq!(Scout::busy_words(&running(&[], 3)), Some("3 requests are being answered".to_string()));
}

#[test]
fn each_card_is_a_step_between_the_memory_and_the_network_and_a_release_without_the_gauge_says_so() {
    let mut hardware = machine();
    hardware["cards"] = json!({"cards": [
        {"index": "0", "name": "NVIDIA GeForce RTX 3090", "address": "0000:01:00.0"},
        {"index": "1", "name": "NVIDIA GeForce RTX 5090", "address": "0000:03:00.0"}
    ], "peers": []});
    let kinds = |steps: &[(Value, Result<(), String>)]| {
        steps.iter().map(|(said, _)| said["kind"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let with = laid_out_on(&hardware, "https://controller.example", Some("/release/card-bandwidth"));
    assert_eq!(kinds(&with), ["disk", "disk", "disk", "disk", "memory", "card", "card", "network"]);
    assert_eq!(
        with[5],
        (json!({"kind": "card", "seconds": 2.0, "target": "0000:01:00.0", "name": "NVIDIA GeForce RTX 3090"}), Ok(()))
    );
    let without = laid_out_on(&hardware, "https://controller.example", None);
    assert_eq!(without[6].1, Err("this scout's release carries no card gauge: a release from before it".to_string()));
    assert_eq!(
        kinds(&laid_out("https://controller.example")),
        ["disk", "disk", "disk", "disk", "memory", "network"],
        "no card read, no card step"
    );
}

/// The machine's programs as the test says they answer: by the program's name, its exit code and what it prints; the asked lines kept.
struct HandPrograms {
    answers: Vec<(&'static str, i32, String)>,
    asked: Mutex<Vec<String>>,
}

impl HandPrograms {
    fn answering(answers: Vec<(&'static str, i32, &str)>) -> Arc<Self> {
        Arc::new(Self {
            answers: answers.into_iter().map(|(name, code, said)| (name, code, said.to_string())).collect(),
            asked: Mutex::new(Vec::new()),
        })
    }
}

impl Commands for HandPrograms {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        self.asked.lock().unwrap().push(argv.join(" "));
        let (_, code, said) = self.answers.iter().find(|(name, _, _)| argv[0].ends_with(name)).ok_or(NoAnswer::NotFound)?;
        Ok(Ran { code: Some(*code), stdout: said.clone(), stderr: String::new() })
    }
}

const BUSY: &str = "00000000:03:00.0, /home/u/basalt/releases/basalt-v0.3.2-linux-x64/bin/basalt\n";
const MEASURED: &str = r#"{"ok": true, "address": "0000:01:00.0", "toCard": {"bytes": 13421772800, "seconds": 1.0051}, "fromCard": {"bytes": 13421772800, "seconds": 1.0180}}"#;

fn card(programs: &Arc<HandPrograms>, address: &str) -> Result<Reading, String> {
    let commands: Arc<dyn Commands> = Arc::clone(programs) as Arc<dyn Commands>;
    CardCopy::new(PathBuf::from("/release/card-bandwidth"), address.to_string(), 2.0, commands).read()
}

#[test]
fn a_free_card_is_copied_to_and_from_and_a_busy_one_is_left_alone() {
    let programs = HandPrograms::answering(vec![("nvidia-smi", 0, BUSY), ("card-bandwidth", 0, MEASURED)]);
    let free = card(&programs, "0000:01:00.0").unwrap();
    assert_eq!((free.bytes, free.took, free.said.get("fromCardGbs")), (13_421_772_800, 1.0051, Some(&json!(13.184))));
    assert_eq!(free.gbs().map(|gbs| (gbs * 1000.0).round() / 1000.0), Some(13.354), "RAM → card, a second of copies of 256 MiB");
    assert_eq!(programs.asked.lock().unwrap().last().unwrap(), "/release/card-bandwidth 0000:01:00.0 2");
    let busy = card(&programs, "0000:03:00.0").unwrap_err();
    assert_eq!(busy, "a program computes on it (basalt): measured once it is free");
    assert!(
        !programs.asked.lock().unwrap().iter().any(|line| line.ends_with("0000:03:00.0 2")),
        "negative: a busy card is never copied to"
    );
}

#[test]
fn a_card_whose_state_is_not_known_is_not_measured_and_the_gauge_s_refusal_is_its_words() {
    let no_smi = HandPrograms::answering(vec![("card-bandwidth", 0, MEASURED)]);
    assert_eq!(card(&no_smi, "0000:01:00.0").unwrap_err(), "nvidia-smi is not there to say whether a program computes on it");
    let smi_failed = HandPrograms::answering(vec![("nvidia-smi", 9, ""), ("card-bandwidth", 0, MEASURED)]);
    assert_eq!(card(&smi_failed, "0000:01:00.0").unwrap_err(), "nvidia-smi did not say whether a program computes on it");
    let full = HandPrograms::answering(vec![
        ("nvidia-smi", 0, ""),
        ("card-bandwidth", 1, r#"{"ok": false, "error": "the card has no room for a 256 MiB copy: out of memory"}"#),
    ]);
    assert_eq!(card(&full, "0000:01:00.0").unwrap_err(), "the card has no room for a 256 MiB copy: out of memory");
    let mute = HandPrograms::answering(vec![("nvidia-smi", 0, ""), ("card-bandwidth", 0, "")]);
    assert_eq!(card(&mute, "0000:01:00.0").unwrap_err(), "the card gauge said nothing it could read");
}

#[test]
fn one_card_under_two_spellings_of_its_address() {
    assert!(CardCopy::same_card("0000:01:00.0", "00000000:01:00.0") && CardCopy::same_card("0000:0A:00.0", "0000:0a:00.0"));
    assert!(!CardCopy::same_card("0000:01:00.0", "0000:03:00.0") && !CardCopy::same_card("0001:01:00.0", "0000:01:00.0"));
    assert!(!CardCopy::same_card("", "0000:01:00.0"), "negative: no address is no card");
}
