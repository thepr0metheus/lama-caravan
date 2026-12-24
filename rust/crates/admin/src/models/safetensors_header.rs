//! A safetensors file's own word on how long it is (issue #763): eight bytes say how long its header is, the header — a JSON table — where the bytes
//! of each tensor lie after it, and nothing follows the last of them. A file cut short, or written only in part, is not of that length.

use serde_json::{Map, Value};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

/// The reading.
pub struct SafetensorsHeader;

impl SafetensorsHeader {
    /// How such a file is named: it starts with no mark of its own.
    pub const ENDING: &'static str = ".safetensors";
    /// The longest header read here; one of 50 000 tensors is half of it.
    const LONGEST: u64 = 16 << 20;

    /// Whether the file at `path` is as long as its header says. A header that does not read says nothing, and the file is not told as whole.
    pub fn fits(path: &Path) -> bool {
        let bytes = path.metadata().ok().map(|meta| meta.len());
        bytes.is_some() && Self::length(path) == bytes
    }

    /// The length the header says.
    fn length(path: &Path) -> Option<u64> {
        let mut file = File::open(path).ok()?;
        let mut start = [0; 8];
        file.read_exact(&mut start).ok()?;
        let header = Some(u64::from_le_bytes(start)).filter(|bytes| *bytes <= Self::LONGEST)?;
        let table: Map<String, Value> = serde_json::from_reader(BufReader::new(file.take(header))).ok()?;
        let end = |tensor: &Value| tensor.get("data_offsets")?.get(1)?.as_u64();
        let ends: Option<Vec<u64>> =
            table.iter().filter(|(name, _)| *name != "__metadata__").map(|(_, tensor)| end(tensor)).collect();
        (8 + header).checked_add(ends?.into_iter().max()?)
    }
}

#[cfg(test)]
mod tests;
