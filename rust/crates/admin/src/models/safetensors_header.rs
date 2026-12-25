//! A safetensors file's own word on how long it is (issue #763): eight bytes say how long its header is, the header — a JSON table — where the bytes
//! of each tensor lie after it, one after another with no byte left out, and nothing follows the last of them. A file cut short, or written only in
//! part, is not of that length.

use serde_json::{Map, Value};
use std::fs::File;
use std::io::{BufReader, Read};

/// The reading.
pub struct SafetensorsHeader;

impl SafetensorsHeader {
    /// How such a file is named: it starts with no mark of its own.
    pub const ENDING: &'static str = ".safetensors";
    /// The longest header read here; one of 50 000 tensors is half of it.
    const LONGEST: u64 = 16 << 20;

    /// Whether `file`, just opened, is as long as its header says. A header that does not read says nothing, and the file is not told as whole.
    pub fn fits(file: &File) -> bool {
        let bytes = file.metadata().ok().map(|meta| meta.len());
        bytes.is_some() && Self::length(file) == bytes
    }

    /// The length the header says; none where a place is left out between the tensors, or two have the same one, or a field of theirs is not as the format
    /// has it: no whole file is written so.
    fn length(mut file: &File) -> Option<u64> {
        let mut start = [0; 8];
        file.read_exact(&mut start).ok()?;
        let header = Some(u64::from_le_bytes(start)).filter(|bytes| *bytes <= Self::LONGEST)?;
        let mut table: Map<String, Value> = serde_json::from_reader(BufReader::new(file.take(header))).ok()?;
        let are_words = |said: Value| said.as_object().is_some_and(|said| said.values().all(Value::is_string));
        if !table.remove("__metadata__").is_none_or(are_words) {
            return None;
        }
        let mut places =
            table.values().map(Self::place).collect::<Option<Vec<(u64, u64)>>>().filter(|places| !places.is_empty())?;
        places.sort_unstable();
        let end = places.iter().try_fold(0, |end, (from, to)| (*from == end && to >= from).then_some(*to))?;
        (8 + header).checked_add(end)
    }

    /// From where to where a tensor lies; none where its header does not say its type and its shape too. What its shape and type make is not compared with its
    /// place: which types there are is not known here.
    fn place(tensor: &Value) -> Option<(u64, u64)> {
        let shape = tensor.get("shape")?.as_array()?;
        let [from, to] = tensor.get("data_offsets")?.as_array()?.as_slice() else { return None };
        let is_said = tensor.get("dtype")?.is_string() && shape.iter().all(Value::is_u64);
        is_said.then_some((from.as_u64()?, to.as_u64()?))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
