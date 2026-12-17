//! Format metadata that affects physical bounds. GGUF split.no is zero-based, filenames are one-based.
use super::{GgufHeader, NoHeader};

#[derive(Default)]
pub(super) struct Layout {
    alignment: Option<u64>,
    number: Option<u64>,
    count: Option<u64>,
    tensors: Option<u64>,
}

impl Layout {
    pub(super) fn read(
        &mut self,
        reader: &mut GgufHeader,
        key: &str,
        code: u32,
        pos: u64,
        indexed: bool,
    ) -> Result<bool, NoHeader> {
        let (field, kind) = match key {
            "general.alignment" => (&mut self.alignment, 4), // UINT32
            "split.no" if indexed => (&mut self.number, 2),  // UINT16
            "split.count" if indexed => (&mut self.count, 2),
            "split.tensors.count" if indexed => (&mut self.tensors, 5), // INT32
            _ => return Ok(false),
        };
        if code != kind || field.is_some() {
            return Err(NoHeader);
        }
        *field = Some(reader.number(code, pos)?.as_u64().ok_or(NoHeader)?);
        Ok(true)
    }

    pub(super) fn alignment(&self) -> Result<u64, NoHeader> {
        // GGUF specifies 32 without the key, otherwise a positive multiple of eight.
        let alignment = self.alignment.unwrap_or(GgufHeader::ALIGNMENT);
        if alignment == 0 || !alignment.is_multiple_of(8) {
            return Err(NoHeader);
        }
        Ok(alignment)
    }

    /// Each shard can repeat the whole model's tensor count or omit it.
    pub(super) fn check_split(&self, number: usize, count: usize, declared: &mut Option<u64>) -> Result<(), NoHeader> {
        if self.number.is_some_and(|n| n != number as u64) || self.count.is_some_and(|n| n != count as u64) {
            return Err(NoHeader);
        }
        if let Some(n) = self.tensors {
            if n == 0 || declared.is_some_and(|previous| previous != n) {
                return Err(NoHeader);
            }
            *declared = Some(n);
        }
        Ok(())
    }
}
