//! What a machine's scout is old enough to be asked, apart from `start.rs`, which builds the request: a scout's version read as numbers, and
//! the comparison a gate is made of. Its own reason to change — a release of the scout opens a door, and the gate that names it moves here,
//! while the payload it gates stays in `start.rs`.

use rules::Coerce;

/// The version of a scout as numbers.
pub struct ScoutVersion;

impl ScoutVersion {
    /// Unknown versions cannot be trusted to disconnect the engine output.
    pub(crate) fn quiet_checks(host: &serde_json::Value) -> bool {
        host.get("scoutVersion")
            .and_then(serde_json::Value::as_str)
            .and_then(Self::of)
            .is_some_and(|v| v.as_slice() >= &[2, 88, 0])
    }

    /// `(2, 9, 0)` from "2.9.0" (a suffix such as ".dev1" ends it); `None` for no number at all.
    pub fn of(text: &str) -> Option<Vec<u32>> {
        let mut parts = Vec::new();
        for piece in Coerce::strip(text).split('.') {
            if piece.is_empty() || !piece.chars().all(|digit| digit.is_ascii_digit()) {
                break;
            }
            parts.push(piece.parse().ok()?);
        }
        (!parts.is_empty()).then_some(parts)
    }

    /// Whether `have` is known to be older than `need`: a version nothing said is given the benefit of the doubt.
    pub fn older(have: &str, need: &[u32]) -> bool {
        Self::of(have).is_some_and(|parts| parts.as_slice() < need)
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    use super::ScoutVersion;

    #[test]
    fn a_version_reads_up_to_its_suffix() {
        assert_eq!(ScoutVersion::of("2.9.0"), Some(vec![2, 9, 0]));
        assert_eq!(ScoutVersion::of("2.9.dev1"), Some(vec![2, 9]));
        assert_eq!(ScoutVersion::of("dev"), None);
        assert!(ScoutVersion::older("2.8.9", &[2, 9, 0]));
        assert!(!ScoutVersion::older("2.9.0", &[2, 9, 0]));
        assert!(!ScoutVersion::older("", &[2, 9, 0]));
    }
}
