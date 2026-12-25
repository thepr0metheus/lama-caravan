//! The room a store has for an agent's download: its disk's free bytes, less what the running downloads still have to write, less the
//! reserve that must stay free after it (`CARAVAN_AGENT_DOWNLOAD_RESERVE_GIB`, 20 GiB unless said): the crew's builds and logs write to
//! the same disk. A disk that does not answer is no room at all, not free room.

use super::super::downloads::Downloads;
use super::super::stores::ModelStore;
use super::ModelRefusal;
use crate::app::App;
use os::Disk;
use serde_json::{Value, json};
use std::path::Path;

/// A store's disk, as measured now.
pub struct Room {
    /// `(size, free)` in bytes; none where the system would not say.
    disk: Option<(u64, u64)>,
    /// What the running downloads still have to write.
    pending: i64,
    /// What must stay free after the download.
    reserve: i64,
}

impl Room {
    const GIB: i64 = 1 << 30;

    /// The store's disk now, and the reserve the controller is told to keep.
    pub fn of(app: &App, store: &ModelStore) -> Self {
        let reserve = app.paths.agent_download_reserve_gib.max(0).saturating_mul(Self::GIB);
        Self::measured(Disk::usage(Path::new(&store.path)), Downloads::of(app).pending_bytes(), reserve)
    }

    /// A room of these figures.
    pub fn measured(disk: Option<(u64, u64)>, pending: i64, reserve: i64) -> Self {
        Self { disk, pending, reserve }
    }

    /// The figures, as the answers name them; `null` where the disk did not answer.
    pub fn said(&self) -> Value {
        json!({"totalBytes": self.disk.map(|(total, _)| total), "freeBytes": self.disk.map(|(_, free)| free),
            "pendingBytes": self.pending, "reserveBytes": self.reserve})
    }

    fn gib(bytes: i64) -> String {
        format!("{:.1} GiB", bytes as f64 / Self::GIB as f64)
    }

    /// Whether `need` more bytes fit and leave the reserve free; the refusal names, in words and in bytes, what is asked, what is free,
    /// what running downloads still write and what must stay.
    pub fn fits(&self, need: i64) -> Result<(), ModelRefusal> {
        if need <= 0 {
            return Ok(());
        }
        let Some((_, free)) = self.disk else {
            return Err(ModelRefusal::new(
                503,
                "space_unknown",
                "the store's disk does not say how much room it has: the controller does not count unknown room as free",
            )
            .with("needBytes", json!(need)));
        };
        let free = i64::try_from(free).unwrap_or(i64::MAX); // absent-ok: a disk beyond i64 bytes has room
        if need.saturating_add(self.reserve) <= free.saturating_sub(self.pending) {
            return Ok(());
        }
        let words = format!(
            "not enough room in the store: the download needs {} ({need} bytes), the disk has {} free, running downloads still write {} and {} must stay free after it; ask for a smaller file, or ask the operator to delete copies on /models or to lower CARAVAN_AGENT_DOWNLOAD_RESERVE_GIB",
            Self::gib(need),
            Self::gib(free),
            Self::gib(self.pending),
            Self::gib(self.reserve)
        );
        Err(ModelRefusal::new(507, "no_space", words)
            .with("needBytes", json!(need))
            .with("freeBytes", json!(free))
            .with("pendingBytes", json!(self.pending))
            .with("reserveBytes", json!(self.reserve)))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::*;

    const GIB: i64 = 1 << 30;

    #[test]
    fn room_is_the_free_bytes_less_the_running_downloads_and_the_reserve_and_unknown_room_is_none() {
        let free = 26 * GIB as u64;
        let refused = Room::measured(Some((100 * GIB as u64, free)), 0, 20 * GIB).fits(40 * GIB).unwrap_err();
        assert_eq!((refused.status, refused.code), (507, "no_space"));
        let said = refused.answer();
        assert_eq!(
            said["error"],
            "not enough room in the store: the download needs 40.0 GiB (42949672960 bytes), the disk has 26.0 GiB free, running downloads still write 0.0 GiB and 20.0 GiB must stay free after it; ask for a smaller file, or ask the operator to delete copies on /models or to lower CARAVAN_AGENT_DOWNLOAD_RESERVE_GIB"
        );
        assert_eq!((said["needBytes"].clone(), said["freeBytes"].clone()), (json!(40 * GIB), json!(26 * GIB)));
        assert_eq!((said["pendingBytes"].clone(), said["reserveBytes"].clone()), (json!(0), json!(20 * GIB)));
        assert!(Room::measured(Some((0, free)), 0, 20 * GIB).fits(6 * GIB).is_ok(), "6 GiB leaves the 20 GiB reserve");
        assert!(Room::measured(Some((0, free)), 0, 20 * GIB).fits(6 * GIB + 1).is_err(), "negative: a byte past the reserve");
        assert!(
            Room::measured(Some((0, free)), GIB, 20 * GIB).fits(6 * GIB).is_err(),
            "negative: what running downloads write is taken"
        );
        let unknown = Room::measured(None, 0, 0).fits(1).unwrap_err();
        assert_eq!((unknown.status, unknown.code), (503, "space_unknown"), "negative: a disk that does not answer is no room");
        assert!(Room::measured(None, 0, 20 * GIB).fits(0).is_ok(), "nothing to write needs no room");
        assert_eq!(
            Room::measured(None, 3, 5).said(),
            json!({"totalBytes": null, "freeBytes": null, "pendingBytes": 3, "reserveBytes": 5})
        );
    }
}
