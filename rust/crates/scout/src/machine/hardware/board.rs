//! The board and the processor, as the kernel names them: `/sys/class/dmi/id` and `/proc/cpuinfo` with the processor's caches.

use super::Facts;
use super::sys::SysRoot;
use serde_json::Value;
use std::collections::BTreeSet;

/// The board: its maker, name and revision, its firmware, and the system the maker sold it as.
pub struct Board;

impl Board {
    const DMI: &'static str = "/sys/class/dmi/id";
    /// What a maker writes where it names nothing: such a field is not known, and no name.
    const PLACEHOLDERS: [&'static str; 7] = [
        "system product name",
        "system manufacturer",
        "system version",
        "to be filled by o.e.m.",
        "default string",
        "not specified",
        "o.e.m.",
    ];

    /// `{maker, name, version, firmware: {maker, version, date}, system: {maker, product}}`, each field only where the board says it; `None` when it
    /// says nothing at all.
    pub fn read(sys: &SysRoot) -> Option<Value> {
        let field = |name: &str| {
            let said = sys.text(&format!("{}/{name}", Self::DMI))?;
            (!Self::PLACEHOLDERS.contains(&said.to_lowercase().as_str())).then_some(said)
        };
        let mut board = Facts::new();
        board.put("maker", field("board_vendor"));
        board.put("name", field("board_name"));
        board.put("version", field("board_version"));
        let mut firmware = Facts::new();
        firmware.put("maker", field("bios_vendor"));
        firmware.put("version", field("bios_version"));
        firmware.put("date", field("bios_date"));
        board.nest("firmware", firmware);
        let mut system = Facts::new();
        system.put("maker", field("sys_vendor"));
        system.put("product", field("product_name"));
        board.nest("system", system);
        board.done()
    }
}

/// The processor: its model, and how many sockets, cores, threads and L3 groups it has. A group of cores around one L3 is a die on AMD's desktop parts,
/// and what bounds how fast the cores read memory.
pub struct Processor;

impl Processor {
    const CPUS: &'static str = "/sys/devices/system/cpu";

    /// `{model, sockets, cores, threads, l3Groups}`, each only where the kernel says it; `None` when `/proc/cpuinfo` cannot be read.
    pub fn read(sys: &SysRoot) -> Option<Value> {
        let text = sys.text("/proc/cpuinfo")?;
        let (mut threads, mut model, mut socket) = (0_usize, None, String::new());
        let (mut sockets, mut cores) = (BTreeSet::new(), BTreeSet::new());
        for line in text.lines() {
            let Some((key, word)) = line.split_once(':') else {
                continue;
            };
            match (key.trim(), word.trim()) {
                ("processor", _) => threads += 1,
                ("model name", word) if model.is_none() => model = Some(word.to_string()),
                ("physical id", word) => {
                    socket = word.to_string();
                    sockets.insert(socket.clone());
                }
                ("core id", word) => {
                    cores.insert((socket.clone(), word.to_string()));
                }
                _ => {}
            }
        }
        let mut facts = Facts::new();
        facts.put("model", model);
        facts.put("sockets", (!sockets.is_empty()).then_some(sockets.len()));
        facts.put("cores", (!cores.is_empty()).then_some(cores.len()));
        facts.put("threads", (threads > 0).then_some(threads));
        facts.put("l3Groups", Self::l3_groups(sys));
        facts.done()
    }

    /// How many different L3 caches the cores share; `None` when the kernel names no L3.
    fn l3_groups(sys: &SysRoot) -> Option<usize> {
        let is_cpu = |name: &&String| {
            name.strip_prefix("cpu").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
        };
        let groups: BTreeSet<String> = sys
            .names(Self::CPUS)
            .iter()
            .filter(is_cpu)
            .filter_map(|cpu| {
                let cache = format!("{}/{cpu}/cache/index3", Self::CPUS);
                (sys.text(&format!("{cache}/level")).as_deref() == Some("3"))
                    .then(|| sys.text(&format!("{cache}/shared_cpu_list")))
                    .flatten()
            })
            .collect();
        (!groups.is_empty()).then_some(groups.len())
    }
}
