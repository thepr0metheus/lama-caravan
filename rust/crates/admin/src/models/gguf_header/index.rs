//! One span calculation for scan summaries and selected parts.
use super::{File, GgufHeader, NoHeader, PartIndex, Tensors};

use crate::domain::aliases::ReadyAliasesTable;
use serde_json::{Value, json};

impl GgufHeader {
    /// Independent of user settings: a scout can scan before any build exists.
    /// Null marks a complete scan with no match. An unreadable directory emits no summary.
    pub(super) fn scan_sizes(tensors: Option<Tensors>) -> Option<Value> {
        let ready = ReadyAliasesTable::get().ok()?;
        let mut index = PartIndex::default();
        Self::index_tensors(tensors, &mut index).ok()?;
        let mut sizes = serde_json::Map::new();
        for role in rules::PartSizes::GGUF {
            let row = ready.aliases().iter().find(|row| row.role == Some(role))?;
            let size = index.union(&[row.part.as_ref()?]);
            let bytes = if size.get("pieces")?.as_u64()? == 0 { None } else { Some(size.get("bytes")?.as_u64()?) };
            sizes.insert(role.id().to_string(), json!(bytes));
        }
        Some(Value::Object(sizes))
    }

    pub(in crate::models) fn add_to(
        file: File,
        index: &mut PartIndex,
        number: usize,
        total: usize,
        declared: &mut Option<u64>,
    ) -> Option<()> {
        let (_, layout) = Self { file, buf: Vec::new() }.facts(Some(index)).ok()?;
        layout.check_split(number, total, declared).ok()
    }

    pub(super) fn index_tensors(tensors: Option<Tensors>, index: &mut PartIndex) -> Result<(), NoHeader> {
        if Self::fits(&tensors) != Some(true) {
            return Err(NoHeader);
        }
        let mut tensors = tensors.ok_or(NoHeader)?;
        tensors.list.sort_unstable_by_key(|t| t.offset);
        let mut end = tensors.data;
        for tensor in tensors.list.into_iter().rev() {
            let span = end.checked_sub(tensor.offset).ok_or(NoHeader)?;
            if tensor.bytes.ok_or(NoHeader)? > span {
                return Err(NoHeader);
            }
            index.push(tensor.name.ok_or(NoHeader)?, span).ok_or(NoHeader)?;
            end = tensor.offset;
        }
        Ok(())
    }
}
