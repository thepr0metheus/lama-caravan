//! Which steps a measurement of this machine takes: each disk and array mounted here, read by the biggest model file of the scout's on it;
//! the memory; each NVIDIA card by the gauge beside the scout; the network to the controller. A file belongs to a disk when it lies on the very file system mounted from it: a path on the
//! NAS under `/mnt` is no file of the root disk, whatever its path's start.

use super::card::CardCopy;
use super::disk::DiskRead;
use super::memory::MemoryCopy;
use super::network::NetworkPull;
use super::step::{Gauge, Step};
use crate::commands::Commands;
use crate::http_client::HttpClient;
use os::clock::Clock;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The file system a path lies on, as the system numbers it: two paths of one number lie on one.
pub trait Devices {
    /// The number of the file system `path` lies on; none for a path that cannot be looked at.
    fn of(&self, path: &Path) -> Option<u64>;
}

/// The system's own numbers.
pub struct SystemDevices;

impl Devices for SystemDevices {
    fn of(&self, path: &Path) -> Option<u64> {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(path).ok().map(|meta| meta.dev())
    }
}

/// What the gauges of a measurement work with: the clock they time by, the way to the controller, the machine's programs, and the card gauge
/// the delivery laid beside the scout (none where it laid none: a Mac's bundle, a release from before it).
pub struct Tools {
    /// The clock the gauges time by.
    pub clock: Arc<dyn Clock>,
    /// The way to the controller.
    pub http: Arc<HttpClient>,
    /// The machine's programs.
    pub commands: Arc<dyn Commands>,
    /// The card gauge, when the release carries one.
    pub card_gauge: Option<PathBuf>,
}

/// A disk or an array the page draws, and the paths mounted from it.
struct Target {
    name: String,
    mounts: Vec<String>,
}

/// What a measurement of this machine is laid out from.
pub struct MeasurePlan<'a> {
    /// The scout's reading of the hardware (`/api/host/hardware`).
    pub hardware: &'a Value,
    /// The model files the scout keeps, with their sizes.
    pub files: Vec<(PathBuf, u64)>,
    /// The controller's address; "" for a scout that has none.
    pub controller: String,
    /// The fleet token the controller takes.
    pub token: String,
    /// The cores the memory is copied by.
    pub threads: usize,
}

impl MeasurePlan<'_> {
    /// How long a disk is read, the memory copied, the network pulled: the owner's choice (#109, note 2629).
    pub const DISK_SECONDS: f64 = 5.0;
    /// See `DISK_SECONDS`.
    pub const MEMORY_SECONDS: f64 = 2.0;
    /// See `DISK_SECONDS`.
    pub const NETWORK_SECONDS: f64 = 5.0;
    /// See `DISK_SECONDS`: a second each way.
    pub const CARD_SECONDS: f64 = 2.0;
    /// A file smaller than this is read through before its disk shows its pace: no file to measure by.
    const MODEL_LEAST: u64 = 256 << 20;

    /// The steps, in their order: the arrays and the disks, the memory, the cards, the network.
    pub fn steps(&self, devices: &dyn Devices, tools: &Tools) -> Vec<Step> {
        let mut steps: Vec<Step> = self.targets().iter().map(|target| self.disk(target, devices, &tools.clock)).collect();
        steps.push(self.memory(&tools.clock));
        steps.extend(self.cards(tools));
        steps.push(self.network(&tools.clock, &tools.http, &tools.commands));
        steps
    }

    /// Each NVIDIA card the reading names, by its address; a release with no card gauge says so for each.
    fn cards(&self, tools: &Tools) -> Vec<Step> {
        let cards = self.hardware.get("cards").and_then(|cards| cards.get("cards")).and_then(Value::as_array);
        cards
            .into_iter()
            .flatten()
            .filter_map(|card| {
                let address = card.get("address").and_then(Value::as_str)?.to_string();
                let mut said = Self::said("card", Self::CARD_SECONDS);
                said.insert("target".to_string(), json!(address));
                if let Some(name) = card.get("name").and_then(Value::as_str) {
                    said.insert("name".to_string(), json!(name));
                }
                let gauge: Result<Box<dyn Gauge>, String> = match &tools.card_gauge {
                    Some(program) => {
                        Ok(Box::new(CardCopy::new(program.clone(), address, Self::CARD_SECONDS, Arc::clone(&tools.commands))))
                    }
                    None => Err("this scout's release carries no card gauge: a release from before it".to_string()),
                };
                Some(Step::new(said, gauge))
            })
            .collect()
    }

    fn list(&self, key: &str) -> Vec<Value> {
        // absent-ok: a reading that names no such list has none of them to measure.
        self.hardware.get("storage").and_then(|storage| storage.get(key)).and_then(Value::as_array).cloned().unwrap_or_default()
    }

    fn names(value: &Value, key: &str) -> Vec<String> {
        value.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
    }

    /// The arrays, then the disks, each with the paths mounted from it; one mounted from nowhere has nothing to read. A disk of an array is
    /// mounted as its array, so it drops out by itself: another partition of it mounted apart is read as that disk.
    fn targets(&self) -> Vec<Target> {
        let mounts: Vec<(String, String)> = self
            .list("mounts")
            .iter()
            .filter_map(|mount| Some((mount.get("device")?.as_str()?.to_string(), mount.get("path")?.as_str()?.to_string())))
            .collect();
        let mounted = |devices: &[String]| -> Vec<String> {
            mounts.iter().filter(|(device, _)| devices.contains(device)).map(|(_, path)| path.clone()).collect()
        };
        let mut targets = Vec::new();
        for array in self.list("arrays") {
            let Some(name) = array.get("name").and_then(Value::as_str) else { continue };
            targets.push(Target { name: name.to_string(), mounts: mounted(&[name.to_string()]) });
        }
        for disk in self.list("disks") {
            let Some(name) = disk.get("name").and_then(Value::as_str) else { continue };
            let mut own = vec![name.to_string()];
            own.extend(Self::names(&disk, "partitions"));
            targets.push(Target { name: name.to_string(), mounts: mounted(&own) });
        }
        targets.retain(|target| !target.mounts.is_empty());
        targets
    }

    fn said(kind: &str, seconds: f64) -> Map<String, Value> {
        let mut said = Map::new();
        said.insert("kind".to_string(), json!(kind));
        said.insert("seconds".to_string(), json!(seconds));
        said
    }

    /// A disk or an array, read by the biggest model file on one of its file systems; with none, nothing of the scout's to read.
    fn disk(&self, target: &Target, devices: &dyn Devices, clock: &Arc<dyn Clock>) -> Step {
        let places: Vec<(u64, &String)> =
            target.mounts.iter().filter_map(|mount| Some((devices.of(Path::new(mount))?, mount))).collect();
        let found = self
            .files
            .iter()
            .filter(|(path, size)| *size >= Self::MODEL_LEAST && !path.to_string_lossy().ends_with(".part"))
            .filter_map(|(path, size)| {
                let device = devices.of(path)?;
                let (_, mount) = places.iter().find(|(on, _)| *on == device)?;
                Some((path, *size, *mount))
            })
            .max_by_key(|(_, size, _)| *size);
        let mut said = Self::said("disk", Self::DISK_SECONDS);
        said.insert("target".to_string(), json!(target.name));
        // absent-ok: a target is kept only with a mount, so a first one is there.
        let mount = found.map_or_else(|| target.mounts.first().cloned().unwrap_or_default(), |(_, _, mount)| mount.clone());
        said.insert("mount".to_string(), json!(mount));
        let gauge: Result<Box<dyn Gauge>, String> = match found {
            Some((path, size, _)) => {
                said.insert("fileBytes".to_string(), json!(size));
                Ok(Box::new(DiskRead::new(path.clone(), Self::DISK_SECONDS, Arc::clone(clock))))
            }
            None => Err("no model file of the scout's lies on it: nothing of its own to read".to_string()),
        };
        Step::new(said, gauge)
    }

    fn memory(&self, clock: &Arc<dyn Clock>) -> Step {
        let mut said = Self::said("memory", Self::MEMORY_SECONDS);
        said.insert("threads".to_string(), json!(self.threads));
        Step::new(said, Ok(Box::new(MemoryCopy::new(self.threads, Self::MEMORY_SECONDS, Arc::clone(clock)))))
    }

    fn network(&self, clock: &Arc<dyn Clock>, http: &Arc<HttpClient>, commands: &Arc<dyn Commands>) -> Step {
        let controller = self.controller.trim().trim_end_matches('/');
        let gauge: Result<Box<dyn Gauge>, String> = if controller.is_empty() {
            Err("this scout has no controller to pull from".to_string())
        } else {
            // The controller sends a little longer than the gauge reads: the reading ends on its own clock, not at the stream's end.
            let url = format!("{controller}/api/fleet/speed?seconds={}", Self::NETWORK_SECONDS as u64 + 2);
            let (http, commands, clock) = (Arc::clone(http), Arc::clone(commands), Arc::clone(clock));
            Ok(Box::new(NetworkPull::new(url, self.token.clone(), Self::NETWORK_SECONDS, http, commands, clock)))
        };
        Step::new(Self::said("network", Self::NETWORK_SECONDS), gauge)
    }
}
