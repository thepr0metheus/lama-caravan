//! A folder of the scout's moved with its files. The owner, 2026-11-03: "when the path is moved, the files move with it; when the folder is removed, they go — let me either delete or move". A move copies
//! each of the scout's own files into the new folder under a name of its own and gives it its name when it is whole; only when every one is there does the setting turn to the new folder, and only when
//! that is written down do the old files go: the next scout looks for its models where the setting says (#770). A move that fails on the way takes its copies back and leaves the old folder as it was. It
//! runs on a thread of its own, as a cache of a hundred GB takes many minutes to an HDD, and the board reads how far it is in the cache's report, while the cache refuses what would change its files
//! under it.

use crate::errors::AppError;
use crate::log::{Log, Thousands};
use crate::models::fetcher::ModelFetcher;
use crate::models::shelf::Shelf;
use crate::models::space::SpaceUnder;
use rules::GroupCopies;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A move under way: which shelf, where to, how far.
#[derive(Debug, Clone)]
struct Moving {
    moved: &'static Shelf,
    to: PathBuf,
    done: u64,
    total: u64,
}

/// Turns the setting to the new folder, or says why it could not be written down.
pub(super) type Switch = Box<dyn FnOnce() -> Result<(), AppError> + Send>;

/// The moves of this scout's folders: one at a time, how far the one under way is, why the last one failed, and how many have ended, so that figures measured before one are measured again.
#[derive(Debug, Default)]
pub struct Relocation {
    now: Mutex<(Option<Moving>, Option<String>, u64)>,
}

impl Relocation {
    fn lock(&self) -> MutexGuard<'_, (Option<Moving>, Option<String>, u64)> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The move under way, in words that say what moves where; none, no words.
    pub fn under_way(&self) -> Option<String> {
        self.lock().0.as_ref().map(|moving| format!("{} is moving to {}", moving.moved.named, moving.to.display()))
    }

    /// Refuses while a move is under way, in its words.
    pub fn refuse_while_moving(&self) -> Result<(), AppError> {
        match self.under_way() {
            Some(words) => Err(AppError::with_status(format!("{words}: try again when it is done"), 409)
                .said(GroupCopies::MOVING, [] as [(&str, &str); 0])),
            None => Ok(()),
        }
    }

    /// Whether a move is under way.
    pub fn is_moving(&self) -> bool {
        self.lock().0.is_some()
    }

    /// How many moves have ended.
    pub fn ended(&self) -> u64 {
        self.lock().2
    }

    /// What the board reads: `moving: {what, to, doneBytes, totalBytes}` while a move is under way, `moveError` when the last one failed.
    pub fn facts(&self) -> Map<String, Value> {
        let now = self.lock();
        let mut out = Map::new();
        if let Some(moving) = &now.0 {
            let said = json!({"what": moving.moved.word, "to": moving.to.display().to_string(), "doneBytes": moving.done, "totalBytes": moving.total});
            out.insert("moving".to_string(), said);
        }
        if let Some(words) = &now.1 {
            out.insert("moveError".to_string(), json!(words));
        }
        out
    }

    /// Takes the one place for a move.
    fn begin(&self, moved: &'static Shelf, to: &Path, total: u64) -> Result<(), AppError> {
        self.refuse_while_moving()?;
        let mut now = self.lock();
        now.0 = Some(Moving { moved, to: to.to_path_buf(), done: 0, total });
        now.1 = None;
        Ok(())
    }

    fn advance(&self, bytes: u64) {
        if let Some(moving) = &mut self.lock().0 {
            moving.done = moving.done.saturating_add(bytes);
        }
    }

    fn end(&self, error: Option<String>) {
        let mut now = self.lock();
        now.0 = None;
        now.1 = error;
        now.2 += 1;
    }
}

impl ModelFetcher {
    /// A move of this shelf's files started (`FileMove::start`): the new folder's disk must keep beside them what the machine still writes, as this shelf's disks say what it has.
    pub(super) fn start_move(&self, files: FileMove, switch: Switch) -> Result<Value, AppError> {
        // Nobody waits an hour for the files to hear that.
        self.folders.cache.can_change()?;
        files.start(self.shelf, &self.relocation, Self::LEFT_FREE, self.disks.as_ref(), switch)
    }
}

/// One move of files: their names inside `from`, copied to the same names inside `to`.
pub struct FileMove {
    /// The folder they leave.
    pub from: PathBuf,
    /// The folder they go to.
    pub to: PathBuf,
    /// Their names inside both.
    pub names: Vec<String>,
}

impl FileMove {
    const CHUNK: usize = 8 << 20;

    /// The bytes it copies: what each file takes, a link nothing.
    pub fn bytes(&self) -> u64 {
        let sizes = self.names.iter().filter_map(|name| fs::symlink_metadata(self.from.join(name)).ok());
        sizes.filter(std::fs::Metadata::is_file).map(|meta| meta.len()).sum()
    }

    /// Refuses a move that would write over a file the new folder already holds, or that its disk cannot take with `left` bytes to spare, as `disks` say what it has free.
    fn refuse_what_cannot_go(&self, total: u64, left: u64, disks: &dyn SpaceUnder) -> Result<(), AppError> {
        let taken: Vec<&String> =
            self.names.iter().filter(|name| fs::symlink_metadata(self.to.join(name)).is_ok()).take(3).collect();
        if !taken.is_empty() {
            let named: Vec<&str> = taken.iter().map(|name| name.as_str()).collect();
            let words = format!(
                "{} already holds {}: choose an empty folder, or delete the files instead of moving them",
                self.to.display(),
                named.join(", ")
            );
            return Err(AppError::with_status(words, 409));
        }
        if let Some(free) = disks.under(&self.to).map(|space| space.free).filter(|free| *free < total.saturating_add(left)) {
            let gib = |bytes: u64| format!("{:.1} GB", bytes as f64 / f64::from(1u32 << 30));
            let words = format!(
                "{} has {} free, and the move needs {} with {} to spare",
                self.to.display(),
                gib(free),
                gib(total),
                gib(left)
            );
            return Err(AppError::with_status(words, 409));
        }
        Ok(())
    }

    /// The move started on a thread of its own: the files copied, then `switch` turns the setting, then the old files go. `relocation` holds how far it is; a disk that cannot take it, or a file the
    /// new folder already holds, refuses it before anything is written. `left`: what the new folder's disk must still have free when the files are in, as `disks` say what it has.
    fn start(
        self,
        moved: &'static Shelf,
        relocation: &Arc<Relocation>,
        left: u64,
        disks: &dyn SpaceUnder,
        switch: Switch,
    ) -> Result<Value, AppError> {
        let total = self.bytes();
        self.refuse_what_cannot_go(total, left, disks)?;
        relocation.begin(moved, &self.to, total)?;
        let answer =
            json!({"moving": true, "dir": self.to.display().to_string(), "totalBytes": total, "files": self.names.len()});
        let keeps = Arc::clone(relocation);
        let spawned = std::thread::Builder::new().name("folder-move".to_string()).spawn(move || {
            let error = self
                .copy(&|bytes| keeps.advance(bytes))
                .and_then(|made| {
                    switch().map_err(|refused| {
                        made.take_back();
                        refused.message
                    })
                })
                .err();
            if error.is_none() {
                self.remove_old();
            }
            Log::line(&format!(
                "[llama-node] {} {} to {}: {} file(s), {} bytes{}",
                moved.named,
                if error.is_none() { "moved" } else { "did not move" },
                self.to.display(),
                self.names.len(),
                Thousands::of(i64::try_from(total).unwrap_or(i64::MAX)),
                error.as_ref().map_or_else(String::new, |words| format!(": {words}"))
            ));
            keeps.end(error);
        });
        if let Err(error) = spawned {
            relocation.end(Some(format!("the move could not start: {error}")));
            return Err(AppError::with_status(format!("the move could not start: {error}"), 500));
        }
        Ok(answer)
    }

    /// Every file copied; on a failure the copies made go, and the words say which file and why.
    fn copy(&self, advance: &dyn Fn(u64)) -> Result<Made, String> {
        let mut made = Made::default();
        for name in &self.names {
            if let Err(error) = made.copy_one(&self.from.join(name), &self.to.join(name), advance) {
                made.take_back();
                return Err(format!("{name}: {}", crate::errors::OsWords::of(&error)));
            }
        }
        Ok(made)
    }

    /// The old files removed, and the folders they leave empty.
    fn remove_old(&self) {
        for name in &self.names {
            drop(fs::remove_file(self.from.join(name)));
        }
        Self::prune(&self.from, &self.names);
    }

    /// The folders of `names` inside `root` that are empty now, deepest first; `root` stays.
    fn prune(root: &Path, names: &[String]) {
        let folders: BTreeSet<PathBuf> = names
            .iter()
            .flat_map(|name| {
                Path::new(name)
                    .ancestors()
                    .skip(1)
                    .filter(|up| !up.as_os_str().is_empty())
                    .map(Path::to_path_buf)
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut folders: Vec<PathBuf> = folders.into_iter().collect();
        folders.sort_by_key(|folder| std::cmp::Reverse(folder.components().count()));
        for folder in folders {
            // Only an empty folder goes: one that holds anything else stays.
            drop(fs::remove_dir(root.join(folder)));
        }
    }
}

/// Only entries created by this move, in creation order. A later occupant of the same name is not ours.
#[derive(Debug, Default)]
struct Made(Vec<(PathBuf, u64, u64)>);

impl Made {
    fn remember(&mut self, path: &Path, meta: &fs::Metadata) {
        self.0.push((path.to_path_buf(), meta.dev(), meta.ino()));
    }

    fn take_back(self) {
        for (path, device, number) in self.0.into_iter().rev() {
            let Ok(now) = path.symlink_metadata() else { continue };
            if (now.dev(), now.ino()) == (device, number) {
                drop(if now.is_dir() { fs::remove_dir(path) } else { fs::remove_file(path) });
            }
        }
    }

    /// Keep a partial copy visible to foreign_files after an interrupted move. A name is ours only after exclusive creation.
    fn temporary(target: &Path) -> std::io::Result<(PathBuf, fs::File)> {
        for number in 0..100 {
            let suffix = if number == 0 { "caravan-move".to_string() } else { format!("caravan-move-{number}") };
            let path = target.with_added_extension(suffix);
            match fs::File::create_new(&path) {
                Ok(file) => return Ok((path, file)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(std::io::ErrorKind::AlreadyExists.into())
    }

    /// One file copied under a name of its own and given its name when whole; a link made again as the link it is.
    fn copy_one(&mut self, source: &Path, target: &Path, advance: &dyn Fn(u64)) -> std::io::Result<()> {
        let missing: Vec<_> = target.ancestors().skip(1).take_while(|folder| !folder.exists()).collect();
        for folder in missing.into_iter().rev() {
            fs::create_dir(folder)?;
            self.remember(folder, &folder.symlink_metadata()?);
        }
        if fs::symlink_metadata(source)?.file_type().is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(source)?, target)?;
            self.remember(target, &target.symlink_metadata()?);
            return Ok(());
        }
        let mut input = fs::File::open(source)?;
        let (part, mut output) = Self::temporary(target)?;
        self.remember(&part, &output.metadata()?);
        let mut buffer = vec![0u8; FileMove::CHUNK];
        loop {
            let read = input.read(&mut buffer)?;
            let Some(chunk) = buffer.get(..read).filter(|chunk| !chunk.is_empty()) else {
                break;
            };
            output.write_all(chunk)?;
            advance(read as u64);
        }
        output.sync_all()?;
        super::files::DownloadedFiles::give_name(&part, target)?;
        if let Some((path, _, _)) = self.0.last_mut() {
            *path = target.to_path_buf();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
