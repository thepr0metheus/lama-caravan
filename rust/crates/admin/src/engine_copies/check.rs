//! A copy checked again (#225): each piece read back from the store and hashed, and the verdict written into its inventory — when, how,
//! and which piece is not whole. The page's mark «the hash matches» says the last verdict and its moment: the one made when the pieces
//! arrived, or the one of the last check; never a check that did not happen.

use super::EngineCopies;
use super::inventory::{CopyChecked, CopyInventory};
use super::store::CopyStore;
use net::Sha256;
use rules::AppError;
use serde_json::Value;
use std::io::Read;
use std::path::Path;

/// The hash of a file of the store, read block by block.
pub(super) struct PieceHash;

impl PieceHash {
    /// Its SHA-256 and its size.
    pub(super) fn of(file: &Path) -> std::io::Result<(String, u64)> {
        let mut opened = std::fs::File::open(file)?;
        let (mut digest, mut block, mut bytes) = (Sha256::new(), vec![0u8; 1 << 20], 0u64);
        loop {
            let count = opened.read(&mut block)?;
            let Some(part) = block.get(..count).filter(|_| count != 0) else {
                break;
            };
            digest.update(part);
            bytes += count as u64;
        }
        Ok((digest.hex(), bytes))
    }
}

impl EngineCopies<'_> {
    /// `{engine, version}`: the copy's pieces hashed again, as a job; its status at once. Refused before the job: no such copy (404), a
    /// store that takes none, a job that runs (409).
    pub fn check(&self, body: &Value) -> Result<Value, AppError> {
        let (engine, version) = Self::named(body)?;
        let store = self.store();
        store.usable().map_err(|refused| AppError::with_status(refused.to_string(), 409))?;
        let inventory = store
            .inventory(&engine, &version)
            .map_err(|why| AppError::with_status(why, 409))?
            .ok_or_else(|| AppError::with_status(format!("no copy of {engine}@{version}"), 404))?;
        let job = &self.app.engine_copies;
        job.begin("check", &inventory.tag(), self.app.now_whole())?;
        let Some(app) = self.app.shared() else {
            job.end(Err("the controller is not shared: no job starts".to_string()), self.app.now_whole());
            return Ok(job.status_since(0));
        };
        let started = std::thread::Builder::new().name("engine-copy".to_string()).spawn(move || {
            let ended = EngineCopies::of(&app).checked(&store, inventory);
            app.engine_copies.end(ended, app.now_whole());
        });
        if let Err(error) = started {
            job.end(Err(format!("the job did not start: {error}")), self.app.now_whole());
        }
        Ok(job.status_since(0))
    }

    /// The check, on the job's thread: every piece hashed, the verdict written; a copy not whole ends the job in words.
    fn checked(&self, store: &CopyStore, mut inventory: CopyInventory) -> Result<(), String> {
        let job = &self.app.engine_copies;
        let mut broken = None;
        for piece in &inventory.pieces {
            job.say(&format!("reading {} (sha256/{})", piece.name, piece.sha256));
            let said = match PieceHash::of(&store.piece(&piece.sha256)) {
                Ok((sha256, _)) if sha256 != piece.sha256 => Some(format!("{}: its SHA-256 is {sha256} now", piece.name)),
                Ok((_, bytes)) if bytes != piece.bytes => {
                    Some(format!("{}: {bytes} bytes, the inventory says {}", piece.name, piece.bytes))
                }
                Ok(_) => None,
                Err(error) => Some(format!("{}: {error}", piece.name)),
            };
            if let Some(why) = said {
                job.say(&why);
                broken.get_or_insert(why);
            }
        }
        inventory.checked = CopyChecked { at: self.app.now_whole(), how: "checked", broken: broken.clone() };
        store.write(&inventory)?;
        match broken {
            None => {
                job.say(&format!("every piece of {} is whole", inventory.tag()));
                Ok(())
            }
            Some(why) => Err(format!("{} is not whole: {why}", inventory.tag())),
        }
    }
}
