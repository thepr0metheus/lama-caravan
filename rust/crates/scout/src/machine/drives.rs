//! Read only the physical drives under the shelves. Reports never wait for sysfs or the system bus.
use super::{Machine, SysRoot};
use crate::commands::Commands;
use rules::Coerce;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::thread::{Builder, JoinHandle};
use std::time::Duration;

#[cfg(test)]
mod tests;

#[derive(Default, Debug)]
pub(super) struct Drives {
    devices: BTreeSet<String>,
    started: Option<f64>,
    pending: Option<JoinHandle<Value>>,
    sample: Value,
}

impl Machine {
    /// Add the last completed sample only to shelves still on the sampled devices.
    pub fn shelf_drives(&self, cache: &mut Value) {
        if self.linux {
            self.answers().drives.update(cache, self.clock.epoch(), &self.commands, SysRoot::machine());
        }
    }
}

impl Drives {
    const SHELVES: [&'static str; 2] = ["/disk", "/work/disk"];
    const BUS: &'static str = "org.freedesktop.UDisks2";
    const NVME: &'static str = "org.freedesktop.UDisks2.NVMe.Controller";

    fn update(&mut self, cache: &mut Value, now: f64, commands: &Arc<dyn Commands>, sys: SysRoot) {
        let devices: BTreeSet<_> =
            Self::SHELVES.iter().filter_map(|path| cache.pointer(path)?.get("device")?.as_str().map(str::to_owned)).collect();
        if self.pending.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(task) = self.pending.take()
        {
            self.sample = task.join().unwrap_or(Value::Null);
        }
        let age = self.started.map(|at| now - at);
        if self.devices == devices && age.is_some_and(|s| (0.0..120.0).contains(&s)) {
            for path in Self::SHELVES {
                if let Some(disk) = cache.pointer_mut(path)
                    && let Some(name) = disk.get("device").and_then(Value::as_str)
                    && let Some(rows) = self.sample.get(name)
                {
                    Coerce::put(disk, "drives", rows.clone());
                }
            }
            if age.is_some_and(|s| s < 60.0) {
                return;
            }
        } else {
            self.sample = Value::Null;
        }
        if devices.is_empty() || self.pending.is_some() {
            return;
        }
        self.devices = devices.clone();
        self.started = Some(now);
        let tools = Arc::clone(commands);
        self.pending = Builder::new().name("shelf-drives".into()).spawn(move || Self::read(&sys, tools.as_ref(), &devices)).ok();
    }

    fn call(tools: &dyn Commands, args: &[&str]) -> Option<Value> {
        let mut argv = vec![
            "busctl",
            "--json=short",
            "--timeout=2s",
            "--allow-interactive-authorization=no",
            "--auto-start=no",
            "call",
            Self::BUS,
        ];
        argv.extend_from_slice(args);
        let ran = tools.run(&argv, Duration::from_secs(3)).ok()?;
        if !ran.ok() {
            return None;
        }
        let mut reply: Value = serde_json::from_str(&ran.stdout).ok()?;
        Some(reply.pointer_mut("/data/0")?.take())
    }

    fn read(sys: &SysRoot, tools: &dyn Commands, devices: &BTreeSet<String>) -> Value {
        let objects = Self::call(tools, &["/org/freedesktop/UDisks2", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects"])
            .unwrap_or(Value::Null);
        let mut sampled = BTreeMap::new();
        let mut result = json!({});
        for device in devices {
            let mut names = BTreeSet::new();
            Self::members(sys, device, &mut names, 0);
            let mut seen = BTreeSet::new();
            let mut rows = Vec::new();
            for name in names {
                let block = format!("/org/freedesktop/UDisks2/block_devices/{name}");
                let path = objects
                    .get(block)
                    .and_then(|o| o.pointer("/org.freedesktop.UDisks2.Block/Drive/data"))
                    .and_then(Value::as_str)
                    .filter(|p| *p != "/");
                let Some(path) = path else {
                    rows.push(json!({"name":name}));
                    continue;
                };
                if seen.insert(path) {
                    rows.push(
                        sampled
                            .entry(path)
                            .or_insert_with(|| Self::drive(tools, objects.get(path).unwrap_or(&Value::Null), path, &name))
                            .clone(),
                    );
                }
            }
            if !rows.is_empty() {
                Coerce::put(&mut result, device, Value::Array(rows));
            }
        }
        result
    }

    // A partition points up to its parent disk. An array points down to each member, possibly another array.
    fn members(sys: &SysRoot, device: &str, names: &mut BTreeSet<String>, depth: u8) {
        let base = format!("/sys/class/block/{device}");
        let Some(real) = sys.real(&base) else {
            names.insert(device.to_string());
            return;
        };
        if sys.has(&format!("{real}/partition"))
            && let Some((disk, _)) = real.rsplit_once('/')
            && let Some(parent) = disk.rsplit('/').next()
            && depth < 16
        {
            Self::members(sys, parent, names, depth + 1);
            return;
        }
        let members = sys.names(&format!("{real}/slaves"));
        if members.is_empty() || depth >= 16 {
            names.insert(device.to_string());
            return;
        }
        for member in members {
            Self::members(sys, &member, names, depth + 1);
        }
    }

    fn drive(tools: &dyn Commands, object: &Value, path: &str, name: &str) -> Value {
        let mut row = json!({"name":name});
        for (key, source) in [("model", "Model"), ("serial", "Serial")] {
            if let Some(text) = object
                .pointer(&format!("/org.freedesktop.UDisks2.Drive/{source}/data"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                Coerce::put(&mut row, key, json!(text));
            }
        }
        let nvme = object.get(Self::NVME);
        let props = nvme.or_else(|| object.get("org.freedesktop.UDisks2.Drive.Ata")).unwrap_or(&Value::Null);
        let number = |key: &str| props.get(key)?.get("data")?.as_u64();
        if number("SmartUpdated").is_none_or(|at| at == 0) {
            return row;
        }
        if let Some(k) = props.pointer("/SmartTemperature/data").and_then(Value::as_f64).filter(|k| *k > 0.0) {
            Coerce::put(&mut row, "temperature", json!(k));
        }
        if nvme.is_none() {
            if let Some(seconds) = number("SmartPowerOnSeconds").filter(|s| *s > 0) {
                Coerce::put(&mut row, "hours", json!(seconds / 3600));
            }
            if let Some(count) = number("SmartNumBadSectors") {
                Coerce::put(&mut row, "badSectors", json!(count));
            }
            return row;
        }
        if let Some(hours) = number("SmartPowerOnHours") {
            Coerce::put(&mut row, "hours", json!(hours));
        }
        if let Some(warnings) = props.pointer("/SmartCriticalWarning/data").and_then(Value::as_array) {
            Coerce::put(&mut row, "warnings", json!(warnings.len()));
        }
        if let Some(attrs) = Self::call(tools, &[path, Self::NVME, "SmartGetAttributes", "a{sv}", "0"]) {
            for key in [
                "percent_used",
                "avail_spare",
                "spare_thresh",
                "media_errors",
                "num_err_log_entries",
                "unsafe_shutdowns",
                "total_data_written",
                "total_data_read",
                "wctemp",
                "cctemp",
            ] {
                if let Some(value) = attrs.get(key).and_then(|v| v.get("data")).and_then(Value::as_u64) {
                    Coerce::put(&mut row, key, json!(value));
                }
            }
        }
        row
    }
}
