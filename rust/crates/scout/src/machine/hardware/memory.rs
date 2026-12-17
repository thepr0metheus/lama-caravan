//! The memory modules, as the firmware's table names them. `udevadm` reads that table for any user, where `dmidecode` needs root.

use super::Facts;
use crate::commands::Commands;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

/// The memory: how many slots there are, and each module in its slot with its size, kind and speed.
pub struct MemoryModules;

impl MemoryModules {
    const ASK: [&'static str; 6] = ["udevadm", "info", "-q", "property", "-p", "/sys/devices/virtual/dmi/id"];
    const TIMEOUT: Duration = Duration::from_secs(4);
    const DEVICE: &'static str = "MEMORY_DEVICE_";
    /// What the table writes where it knows nothing.
    const NOTHING: [&'static str; 4] = ["unknown", "not specified", "none", "no module installed"];

    /// `{slots, maxBytes, modules: [{slot, bank, sizeBytes, kind, speedMts, configuredMts, maker, part, ranks, widthBits}], empty: [{slot, bank}]}`;
    /// `None` when `udevadm` is not here or the table names no memory. The speed a module is sold at (a profile like EXPO or XMP) is not in this table:
    /// `speedMts` is what the module tells the firmware it takes by the standard, `configuredMts` what it runs at. A serial number is never put in the answer: only the fields named below are.
    pub fn read(commands: &dyn Commands) -> Option<Value> {
        let ran = commands.run(&Self::ASK, Self::TIMEOUT).ok().filter(|ran| ran.ok())?;
        let said = Self::properties(&ran.stdout);
        let devices = Self::devices(&said);
        if devices.is_empty() {
            return None;
        }
        let (mut modules, mut empty) = (Vec::new(), Vec::new());
        for fields in devices.values() {
            match Self::module(fields) {
                Some(module) => modules.push(module),
                None => empty.push(Self::slot(fields)),
            }
        }
        let number = |key: &str| said.get(key).and_then(|word| word.parse::<u64>().ok());
        let mut memory = Facts::new();
        memory.put("slots", number("MEMORY_ARRAY_NUM_DEVICES"));
        memory.put("maxBytes", number("MEMORY_ARRAY_MAX_CAPACITY"));
        memory.put("modules", Some(Value::Array(modules)));
        memory.put("empty", Some(Value::Array(empty)));
        memory.done()
    }

    fn properties(text: &str) -> BTreeMap<String, String> {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .map(|(key, word)| (key.trim().to_string(), word.trim().to_string()))
            .collect()
    }

    /// `MEMORY_DEVICE_<n>_<FIELD>`, by n and then by field; a field that says nothing is left out.
    fn devices(said: &BTreeMap<String, String>) -> BTreeMap<u32, BTreeMap<String, String>> {
        let mut devices: BTreeMap<u32, BTreeMap<String, String>> = BTreeMap::new();
        for (key, word) in said {
            let Some((number, field)) = key.strip_prefix(Self::DEVICE).and_then(|rest| rest.split_once('_')) else {
                continue;
            };
            let Ok(number) = number.parse::<u32>() else {
                continue;
            };
            if Self::NOTHING.contains(&word.to_lowercase().as_str()) {
                continue;
            }
            devices.entry(number).or_default().insert(field.to_string(), word.clone());
        }
        devices
    }

    /// The module in a slot; `None` for an empty slot: one the table says is empty, or one with no size.
    fn module(fields: &BTreeMap<String, String>) -> Option<Value> {
        if fields.get("PRESENT").is_some_and(|present| present == "0") {
            return None;
        }
        let number = |key: &str| fields.get(key).and_then(|word| word.parse::<u64>().ok());
        let size = number("SIZE")?;
        let word = |key: &str| fields.get(key).cloned();
        let mut module = Facts::new();
        module.put("slot", word("LOCATOR"));
        module.put("bank", word("BANK_LOCATOR"));
        module.put("sizeBytes", Some(size));
        module.put("kind", word("TYPE"));
        module.put("speedMts", number("SPEED_MTS"));
        module.put("configuredMts", number("CONFIGURED_SPEED_MTS"));
        module.put("maker", word("MANUFACTURER"));
        module.put("part", word("PART_NUMBER"));
        module.put("ranks", number("RANK"));
        module.put("widthBits", number("DATA_WIDTH"));
        Some(module.value())
    }

    fn slot(fields: &BTreeMap<String, String>) -> Value {
        let mut slot = Facts::new();
        slot.put("slot", fields.get("LOCATOR").cloned());
        slot.put("bank", fields.get("BANK_LOCATOR").cloned());
        slot.value()
    }
}
