//! The answers of one round as its judges read them, in a file of their own: without names and in an order of chance.
//!
//! The file is shut with a key made for it alone. That key stands under each judge's own and under the owner's password, so a judge whose key has gone out has
//! no way to the answers left. The file goes when the last judge is done: from then on nobody has to read them but by their names.

use super::key::Shut;
use files::AtomicFile;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The folder of the decks.
pub(super) struct Decks {
    folder: PathBuf,
}

impl Decks {
    const END: &'static str = "deck";

    pub(super) fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn path(&self, round: u64) -> PathBuf {
        self.folder.join(format!("{round}.{}", Self::END))
    }

    /// Writes the deck of `round`, for its owner's eyes and shut. `Err` says why the disk or the system did not.
    pub(super) fn write(&self, round: u64, key: &[u8], deck: &Value) -> Result<(), String> {
        let bytes = Shut::of(key, deck).ok_or("the system did not shut the answers")?;
        AtomicFile::write_private(&self.path(round), &bytes).map_err(|error| error.to_string())
    }

    /// The deck. None for a file that is gone, and for one somebody changed.
    pub(super) fn read(&self, round: u64, key: &[u8]) -> Option<Value> {
        Shut::read(key, &std::fs::read(self.path(round)).ok()?)
    }

    /// Removes the decks of every round but those `needed`; none removes nothing, for then nobody can say which these are. The files are looked at first: a
    /// deck is written after its round, so one that is here has its round among those asked for next. A file that does not go is tried with the next sweep.
    pub(super) fn sweep(&self, needed: impl FnOnce() -> Option<Vec<u64>>) {
        let Ok(files) = std::fs::read_dir(&self.folder) else { return };
        let decks: Vec<_> =
            files.flatten().filter_map(|file| Self::round(&file.path()).map(|round| (round, file.path()))).collect();
        if decks.is_empty() {
            return;
        }
        let Some(needed) = needed() else { return };
        for (_, path) in decks.into_iter().filter(|(round, _)| !needed.contains(round)) {
            drop(std::fs::remove_file(path));
        }
    }

    /// The round whose deck a file is; none for a file that is no deck, which is not ours to remove.
    fn round(path: &Path) -> Option<u64> {
        let deck = path.extension().is_some_and(|end| end == Self::END);
        path.file_stem().filter(|_| deck)?.to_str()?.parse().ok()
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed test stops at the violated invariant")]

    use super::Decks;
    use crate::tests::TestFolder;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_deck_opens_with_its_key_and_goes_when_nobody_needs_it() {
        let folder = TestFolder::new("judging-decks");
        let decks = Decks::at(folder.path.join("decks"));
        let deck = json!({"answers": [{"text": "a word of the answer"}]});
        assert_eq!(decks.read(1, &[1; 32]), None);
        decks.sweep(|| Some(vec![]));
        decks.write(1, &[1; 32], &deck).unwrap();
        decks.write(2, &[2; 32], &deck).unwrap();
        assert_eq!(decks.read(1, &[1; 32]), Some(deck.clone()));
        assert_eq!(decks.read(1, &[2; 32]), None);
        let path = folder.path.join("decks/1.deck");
        assert!(!String::from_utf8_lossy(&std::fs::read(&path).unwrap()).contains("a word"));
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        std::fs::write(folder.path.join("decks/readme.txt"), "somebody's").unwrap();
        decks.sweep(|| None);
        assert!(path.exists(), "nobody can say which are needed: all stay");
        decks.sweep(|| Some(vec![2]));
        assert_eq!(decks.read(1, &[1; 32]), None);
        assert_eq!(decks.read(2, &[2; 32]), Some(deck));
        assert!(folder.path.join("decks/readme.txt").exists(), "negative: a file that is no deck stays");
    }
}
