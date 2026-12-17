//! The copies' folder on the NAS (#225): every piece once, by its SHA-256 (`sha256/<hash>`), and one inventory to a version
//! (`versions/<engine>/<version>.json`). A piece arrives in `incoming/` and goes into place by a rename once its hash is checked, an
//! inventory is replaced whole: a reader sees a whole piece and a whole inventory, or none.
//!
//! The folder is the NAS share's, mounted into the controller's container (deploy/nas/compose.yaml), apart from the data so that the
//! settings' backups do not grow by gigabytes. The controller never makes it: a folder that is not there, or one inside the data that is
//! no mount of its own, is said in words and takes no copy — a copy made there would land in somebody else's place.

use super::inventory::CopyInventory;
use files::AtomicFile;
use net::Randomness;
use os::Disk;
use rules::{EngineFolder, PinForms, PythonJson};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Why the folder takes no copy now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreRefusal {
    /// It is not there.
    Missing(PathBuf),
    /// It lies inside the controller's data and is no mount of its own.
    Inside(PathBuf),
    /// The controller may not write there.
    Unwritable(PathBuf),
}

impl StoreRefusal {
    /// Its word, as the page names it.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Missing(_) => "missing",
            Self::Inside(_) => "inside",
            Self::Unwritable(_) => "unwritable",
        }
    }
}

impl std::fmt::Display for StoreRefusal {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(root) => write!(
                out,
                "{} is not there: the NAS share's folder engines is mounted at it (deploy/nas/compose.yaml), and the controller does not make it",
                root.display()
            ),
            Self::Inside(root) => write!(
                out,
                "{} lies in the controller's data and is no mount of its own: copies there would go into the settings' backups — mount the NAS share's folder engines at it (deploy/nas/compose.yaml)",
                root.display()
            ),
            Self::Unwritable(root) => write!(out, "{} is not writable by the controller", root.display()),
        }
    }
}

/// The folder of the copies.
#[derive(Debug, Clone)]
pub struct CopyStore {
    root: PathBuf,
    /// The controller's data folder: a root inside it must be a mount of its own.
    data: Option<PathBuf>,
    limit: u64,
}

impl CopyStore {
    const PIECES: &'static str = "sha256";
    const VERSIONS: &'static str = "versions";
    const INCOMING: &'static str = "incoming";

    /// The folder `root`, inside the controller's data folder `data` or not, its copies taking `limit` bytes at the most.
    pub fn new(root: PathBuf, data: Option<PathBuf>, limit: u64) -> Self {
        Self { root, data, limit }
    }

    /// Whether the folder takes copies now; why not.
    pub fn usable(&self) -> Result<(), StoreRefusal> {
        if !self.root.is_dir() {
            return Err(StoreRefusal::Missing(self.root.clone()));
        }
        if self.data.as_ref().is_some_and(|data| self.root.starts_with(data)) && !Disk::is_mount(&self.root) {
            return Err(StoreRefusal::Inside(self.root.clone()));
        }
        if !Disk::writable(&self.root) {
            return Err(StoreRefusal::Unwritable(self.root.clone()));
        }
        Ok(())
    }

    /// The folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The most its copies may take, bytes.
    pub fn limit(&self) -> u64 {
        self.limit
    }

    /// What its pieces take, each file once; nothing for a folder not there. A file whose size the system does not say is not counted:
    /// the figure is what is known.
    pub fn used(&self) -> u64 {
        let pieces = fs::read_dir(self.root.join(Self::PIECES)).into_iter().flatten().flatten();
        pieces.filter_map(|entry| entry.metadata().ok()).filter(fs::Metadata::is_file).map(|meta| meta.len()).sum()
    }

    /// What its disk has free for the controller; none when the system does not say.
    pub fn free(&self) -> Option<u64> {
        Disk::usage(&self.root).map(|(_, free)| free)
    }

    /// The file of the piece `sha256`.
    pub fn piece(&self, sha256: &str) -> PathBuf {
        self.root.join(Self::PIECES).join(sha256)
    }

    /// Whether the piece `sha256` is kept, of `bytes`.
    pub fn holds(&self, sha256: &str, bytes: u64) -> bool {
        fs::metadata(self.piece(sha256)).is_ok_and(|meta| meta.is_file() && meta.len() == bytes)
    }

    /// A new file for a piece on its way, in `incoming/`.
    pub fn incoming(&self) -> Result<PathBuf, String> {
        let folder = self.root.join(Self::INCOMING);
        fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
        // absent-ok: a system with no random bytes names the file by the process; one job runs at a time.
        let word = Randomness::bytes(6)
            .map_or_else(|| std::process::id().to_string(), |bytes| bytes.iter().map(|byte| format!("{byte:02x}")).collect());
        Ok(folder.join(format!("{word}.part")))
    }

    /// What a job left on its way in: a job runs alone, so whatever lies in `incoming/` when one starts is a piece nobody finished.
    pub fn clear_incoming(&self) {
        // A folder not there holds nothing to clear.
        drop(fs::remove_dir_all(self.root.join(Self::INCOMING)));
    }

    /// The file `arrived`, its hash checked to be `sha256`, kept as that piece: renamed into place, or let go when the store holds the
    /// piece already. Whether it was new.
    pub fn keep(&self, arrived: &Path, sha256: &str) -> Result<bool, String> {
        if !PinForms::sha256(sha256) {
            return Err(format!("{sha256:?} is no SHA-256"));
        }
        let place = self.piece(sha256);
        if place.is_file() {
            fs::remove_file(arrived).map_err(|error| format!("{}: {error}", arrived.display()))?;
            return Ok(false);
        }
        let folder = self.root.join(Self::PIECES);
        fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
        fs::rename(arrived, &place).map_err(|error| format!("{}: {error}", place.display()))?;
        Ok(true)
    }

    /// The inventory's file of `engine`'s `version`; none for words that name no folder.
    fn inventory_file(&self, engine: &str, version: &str) -> Option<PathBuf> {
        (EngineFolder::holds(engine) && EngineFolder::holds(version))
            .then(|| self.root.join(Self::VERSIONS).join(engine).join(format!("{version}.json")))
    }

    /// The inventory of `engine`'s `version`: none when there is no copy of it, why when its file does not read.
    pub fn inventory(&self, engine: &str, version: &str) -> Result<Option<CopyInventory>, String> {
        let Some(file) = self.inventory_file(engine, version) else {
            return Err(format!("{engine:?} and {version:?} name no copy"));
        };
        match fs::read(&file) {
            Ok(raw) => Self::parse(&raw).map(Some).map_err(|why| format!("{}: {why}", file.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{}: {error}", file.display())),
        }
    }

    fn parse(raw: &[u8]) -> Result<CopyInventory, String> {
        let said: Value = serde_json::from_slice(raw).map_err(|error| error.to_string())?;
        CopyInventory::read(&said)
    }

    /// Every inventory, in the order of engines and versions: each read, or its file and why it does not read.
    pub fn inventories(&self) -> Vec<Result<CopyInventory, (PathBuf, String)>> {
        let mut files: Vec<PathBuf> = fs::read_dir(self.root.join(Self::VERSIONS))
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|engine| fs::read_dir(engine.path()).into_iter().flatten().flatten())
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
            .collect();
        files.sort();
        files
            .into_iter()
            .map(|file| match fs::read(&file) {
                Ok(raw) => Self::parse(&raw).map_err(|why| (file, why)),
                Err(error) => Err((file, error.to_string())),
            })
            .collect()
    }

    /// `inventory` written whole, in place of the one of its version.
    pub fn write(&self, inventory: &CopyInventory) -> Result<(), String> {
        let file = self
            .inventory_file(&inventory.engine, &inventory.version)
            .ok_or_else(|| format!("{} names no copy", inventory.tag()))?;
        AtomicFile::write(&file, PythonJson::spaced_letters(&inventory.json()).as_bytes())
            .map_err(|error| format!("{}: {error}", file.display()))
    }

    /// The copy of `engine`'s `version` taken away: its inventory, then each piece no other inventory names. The bytes that went. An
    /// inventory that does not read may name a piece: then no piece goes, and the words say why.
    pub fn remove(&self, engine: &str, version: &str) -> Result<(u64, Option<String>), String> {
        let file = self.inventory_file(engine, version).ok_or_else(|| format!("{engine:?} and {version:?} name no copy"))?;
        fs::remove_file(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        let mut named = std::collections::BTreeSet::new();
        for read in self.inventories() {
            match read {
                Ok(inventory) => named.extend(inventory.pieces.into_iter().map(|piece| piece.sha256)),
                Err((file, why)) => {
                    return Ok((0, Some(format!("no piece went: {} does not read ({why}) and may name one", file.display()))));
                }
            }
        }
        let mut freed = 0;
        for entry in fs::read_dir(self.root.join(Self::PIECES)).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if named.contains(&name) {
                continue;
            }
            let gone = |error: std::io::Error| format!("{}: {error}", entry.path().display());
            let bytes = entry.metadata().map_err(gone)?.len();
            fs::remove_file(entry.path()).map_err(gone)?;
            freed += bytes;
        }
        Ok((freed, None))
    }
}
