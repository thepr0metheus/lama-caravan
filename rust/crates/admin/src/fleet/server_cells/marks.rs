//! The marks of a cell the operator made, laid over its record with its save (`BuildSave::marks`) or after it: its kind, whether its scout keeps its models, the
//! set it was launched from.

use super::*;

impl ServerCells<'_> {
    /// Cell `id` marked as one the operator made, `marks` laid over its record (whether its scout keeps its models, the set it was
    /// launched from): under the lock, onto the record the document keeps then. This second write after a save put back the whole record
    /// the save had made (the review's I1 on 03f2ef762): a cell deleted since was made again, and a build saved since lost its fields. None
    /// where the document keeps no such cell now.
    pub fn mark_cell(&self, id: &str, marks: &Map<String, Value>) -> Option<Value> {
        self.app.admin.saving(|doc| {
            let mut topology = Topology::of(doc);
            let slot = topology.find_slot(id).filter(|slot| Coerce::truthy(Some(&**slot)))?;
            Self::lay_marks(slot, marks);
            Some(slot.clone())
        })
    }

    /// `marks` over record `slot` of a cell the operator made.
    pub(super) fn lay_marks(slot: &mut Value, marks: &Map<String, Value>) {
        Coerce::put(slot, "kind", json!("serverCell"));
        for (key, value) in marks {
            Coerce::put(slot, key, value.clone());
        }
    }

    /// `mark_cell` of a cell its request names: a cell gone since its save is refused as a request that names no kept cell is.
    pub fn marked(&self, id: &str, marks: &Map<String, Value>) -> Result<Value, AppError> {
        self.mark_cell(id, marks).ok_or_else(|| Self::gone(id))
    }
}
