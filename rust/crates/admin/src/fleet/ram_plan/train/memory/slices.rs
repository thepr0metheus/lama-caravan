//! Place each measured byte range once, in dictionary order.
use super::*;

#[derive(Default)]
pub(super) struct Slices<'a> {
    parts: Vec<(&'a AliasPart, Option<&'a LlamaLayers>)>,
    total: u64,
    disk: serde_json::Map<String, Value>,
}

impl<'a> Slices<'a> {
    /// A mask's full size belongs on its handle. The SSD lane only shows
    /// the part left after earlier placements, including a known zero.
    pub(super) fn placed(
        &mut self,
        index: Option<&PartIndex>,
        id: &str,
        part: &'a AliasPart,
        size: Option<u64>,
        at: Destination,
    ) -> Option<u64> {
        let bytes = size.and_then(|_| self.insert(index, part, None));
        if at == Destination::Ssd {
            self.disk.insert(id.to_owned(), json!(bytes));
        }
        bytes
    }

    pub(super) fn insert(
        &mut self,
        index: Option<&PartIndex>,
        part: &'a AliasPart,
        limit: Option<&'a LlamaLayers>,
    ) -> Option<u64> {
        self.parts.push((part, limit));
        let combined = index?.selection(&self.parts).get("bytes")?.as_u64()?;
        let gained = combined.checked_sub(self.total)?;
        self.total = combined;
        Some(gained)
    }

    pub(super) fn show_disk(self, out: &mut Value) {
        if !self.disk.is_empty() {
            Coerce::put(&mut out["memory"], "diskParts", Value::Object(self.disk));
        }
    }
}
