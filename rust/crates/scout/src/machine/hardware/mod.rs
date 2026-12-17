//! What this machine is made of and how its parts are wired, as Linux tells any user: the board, the processor, the memory modules, every PCI device
//! with the link it trained to, the cards' own word on their links, the disks with the arrays over them and what is mounted where, the network cards.
//! The page of the machine's hardware draws it and works the speeds out (issue #109): the scout says only what it read. A part it cannot read is left
//! out, so the page can say "not known": an unknown is never a zero, an empty word or a guess.

mod board;
mod cards;
mod ioreg;
mod mac;
mod memory;
mod nics;
mod pci;
mod storage;
mod sys;
#[cfg(test)]
mod tests;

pub use sys::SysRoot;

use crate::commands::Commands;
use board::{Board, Processor};
use cards::CardLinks;
use mac::MacHardware;
use memory::MemoryModules;
use nics::Nics;
use pci::PciTree;
use serde_json::{Map, Value, json};
use storage::Storage;

/// One reading of the hardware, through the kernel's files under a root and the machine's tools.
pub struct Hardware<'a> {
    sys: &'a SysRoot,
    commands: &'a dyn Commands,
}

impl<'a> Hardware<'a> {
    /// The hardware under `sys`, its tools asked through `commands`.
    pub fn new(sys: &'a SysRoot, commands: &'a dyn Commands) -> Self {
        Self { sys, commands }
    }

    /// `{ok, system, takenAt, board, processor, memory, pci, cards, storage, network}` as read at `now`; a Mac says `ports` too and no `cards`. On
    /// another system it is `{ok: false, system, takenAt, error}`.
    pub fn reading(&self, system: HardwareSystem, now: f64) -> Value {
        let mut facts = Facts::new();
        match system {
            HardwareSystem::Other => {
                return json!({"ok": false, "system": std::env::consts::OS, "takenAt": now, "error": "the scout reads the hardware on Linux and macOS only"});
            }
            HardwareSystem::Mac => {
                facts.put("ok", Some(true));
                facts.put("system", Some("macos"));
                facts.put("takenAt", Some(now));
                MacHardware::read(self.commands, &mut facts);
                return facts.value();
            }
            HardwareSystem::Linux => {}
        }
        facts.put("ok", Some(true));
        facts.put("system", Some("linux"));
        facts.put("takenAt", Some(now));
        facts.put("board", Board::read(self.sys));
        facts.put("processor", Processor::read(self.sys));
        facts.put("memory", MemoryModules::read(self.commands));
        facts.put("pci", Some(PciTree::read(self.sys, self.commands)));
        facts.put("cards", CardLinks::read(self.commands));
        facts.put("storage", Some(Storage::read(self.sys, self.commands)));
        facts.put("network", Some(Nics::read(self.sys, self.commands)));
        facts.value()
    }
}

/// Which reading a machine gets: the kernel's files on Linux, the system's own tools on a Mac, a refusal anywhere else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HardwareSystem {
    /// `/sys`, `/proc` and the tools beside them.
    Linux,
    /// `system_profiler`, `sysctl`, `ioreg`, `ifconfig`.
    Mac,
    /// Neither: nothing is read.
    Other,
}

/// A record of what was said: a field stands only when it was. What nobody said is a field left out, never a zero or an empty word (the `patterns`
/// skill, №3: absence drawn as normality).
#[derive(Debug, Default)]
struct Facts {
    fields: Map<String, Value>,
}

impl Facts {
    fn new() -> Self {
        Self::default()
    }

    /// `said` under `key`, when it was said.
    fn put<T: Into<Value>>(&mut self, key: &str, said: Option<T>) {
        if let Some(said) = said {
            self.fields.insert(key.to_string(), said.into());
        }
    }

    /// `inner` under `key`, when it holds anything.
    fn nest(&mut self, key: &str, inner: Self) {
        if !inner.fields.is_empty() {
            self.fields.insert(key.to_string(), Value::Object(inner.fields));
        }
    }

    /// The record; `None` when nothing was said at all.
    fn done(self) -> Option<Value> {
        (!self.fields.is_empty()).then_some(Value::Object(self.fields))
    }

    /// The record, empty or not.
    fn value(self) -> Value {
        Value::Object(self.fields)
    }
}
