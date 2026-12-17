//! The memory readers ask for the role. Only measured values contribute to a sum.
use crate::{AliasRole, Coerce};
use serde_json::{Value, json};

/// Sizes are bytes. Null is unknown for the whole model and a complete scan with no match for an input file.
pub struct PartSizes;
impl PartSizes {
    /// GGUF measurements needed even for a build with no saved aliases.
    pub const GGUF: [AliasRole; 2] = [AliasRole::ExpertLayersInRam, AliasRole::LazyMode];

    /// Only a measured value can be used as a number, including zero.
    pub fn read(meta: &Value, role: AliasRole) -> Option<&Value> {
        meta.get("partSizes")?.get(role.id()).filter(|v| v.is_number())
    }

    /// A missing input invalidates the sum. Scanned files with no matches contribute zero only if another file matched.
    pub fn combine<'a>(meta: &mut Value, files: impl Iterator<Item = Option<&'a Value>> + Clone) {
        for role in Self::GGUF {
            let mut matched = false;
            let sum = files.clone().try_fold(0_u64, |sum, file| {
                let value = file?.get("partSizes")?.get(role.id())?;
                if value.is_null() {
                    return Some(sum);
                }
                matched = true;
                sum.checked_add(value.as_u64()?)
            });
            Self::set(meta, role, sum.filter(|_| matched));
        }
    }

    /// Store a reading even when it failed. A measured zero stays a number.
    pub fn set(meta: &mut Value, role: AliasRole, bytes: Option<u64>) {
        if meta.get("partSizes").is_none() {
            Coerce::put(meta, "partSizes", json!({}));
        }
        if let Some(sizes) = meta.get_mut("partSizes") {
            Coerce::put(sizes, role.id(), json!(bytes));
        }
    }
    /// A component subtracted from the model is not part of the remaining weights.
    pub fn take(meta: &mut Value, role: AliasRole) {
        if let Some(sizes) = meta.get_mut("partSizes") {
            Coerce::take(sizes, role.id());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_requires_a_match_and_a_reading_for_every_file() {
        let role = AliasRole::ExpertLayersInRam;
        let mut empty = json!({});
        PartSizes::set(&mut empty, role, None);
        let mut zero = json!({});
        PartSizes::set(&mut zero, role, Some(0));
        let mut total = json!({});
        for (sister, expected) in [(Some(&empty), None), (Some(&zero), Some(0)), (None, None), (Some(&json!({})), None)] {
            PartSizes::combine(&mut total, [Some(&empty), sister].into_iter());
            assert_eq!(PartSizes::read(&total, role).and_then(Value::as_u64), expected);
        }
    }
}
