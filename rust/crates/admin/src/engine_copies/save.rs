//! The pieces of a version's copy the controller fetches itself (#225): the release archive a source pins and the files a package names
//! beside its source (`[[fetch]]`) — each pinned by a SHA-256, so the bytes need no machine to vouch for them, and come once, from their
//! author's address straight to the NAS. Each is hashed as it comes and kept only at its pin; what fails its pin, or does not fit under
//! the copies' limit or on the disk, is not kept. A repository's snapshot and a version's wheels need git and pip, which the controller's
//! image does not have: a machine's scout makes those (docs/engine-packages.md, «Копия на NAS»).

use super::inventory::{CopyPiece, PieceKind};
use super::job::CopyJobMemory;
use super::store::CopyStore;
use net::Sha256;
use plumbing::HttpClient;
use rules::{EnginePlan, EngineSource};
use serde_json::{Map, Value};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

/// A piece the copy needs, by its pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyWant {
    /// What it is.
    pub kind: PieceKind,
    /// Its name: the archive's at its address, a fetched file's in the version's folder.
    pub name: String,
    /// Its author's address.
    pub url: String,
    /// The SHA-256 it is pinned at.
    pub sha256: String,
}

impl CopyWant {
    /// The pieces of `plan` the controller fetches, in the order an install takes them: a source's archive, then the files beside it. A
    /// repository and pip packages give none here: a machine's scout makes their pieces (`ScoutMade`).
    pub fn of(plan: &EnginePlan) -> Vec<Self> {
        let mut wants = match &plan.source {
            EngineSource::Archive { url, sha256, .. } => {
                // absent-ok: an address with no path past its host names the archive by the address itself.
                let name = url.rsplit('/').find(|part| !part.is_empty()).unwrap_or_default();
                vec![Self { kind: PieceKind::Archive, name: name.to_string(), url: url.clone(), sha256: sha256.clone() }]
            }
            EngineSource::Git { .. } | EngineSource::Pip { .. } => Vec::new(),
        };
        wants.extend(plan.fetch.iter().map(|file| Self {
            kind: PieceKind::Fetch,
            name: file.name.clone(),
            url: file.url.clone(),
            sha256: file.sha256.clone(),
        }));
        wants
    }

    /// Whether a copy of `plan` takes a machine's scout: a repository's snapshot, a pip source's wheels.
    pub fn takes_a_scout(plan: &EnginePlan) -> bool {
        matches!(plan.source, EngineSource::Git { .. } | EngineSource::Pip { .. })
    }
}

/// A piece a scout made, as it said it: what it is, under what name, its SHA-256 and its size, and what else is known of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadePiece {
    /// What it is: a snapshot, wheels.
    pub kind: PieceKind,
    /// Its name on the scout.
    pub name: String,
    /// Its SHA-256, as the scout said it.
    pub sha256: String,
    /// Its size, as the scout said it.
    pub bytes: u64,
    /// Its author's address: a snapshot's repository; none for wheels.
    pub url: Option<String>,
    /// What else is known of it, as the inventory keeps it (`CopyPiece::facts`).
    pub facts: Map<String, Value>,
}

/// Sizes in the words of a refusal and of a download's progress: bytes below a MiB — a small file is never «0.0 MiB», as if nothing
/// came —, MiB below a GiB, GiB from it.
struct SizeWords;

impl SizeWords {
    fn of(bytes: u64) -> String {
        let mib = bytes as f64 / f64::from(1u32 << 20);
        if bytes < 1 << 20 {
            format!("{bytes} bytes")
        } else if mib >= 1024.0 {
            format!("{:.1} GiB", mib / 1024.0)
        } else {
            format!("{mib:.1} MiB")
        }
    }
}

/// The fetching of pieces into the store, its lines into the job.
pub struct CopyFetch<'a> {
    /// The asking side.
    pub http: &'a HttpClient,
    /// Where the pieces land.
    pub store: &'a CopyStore,
    /// The job that says how it goes.
    pub job: &'a CopyJobMemory,
}

impl CopyFetch<'_> {
    /// How long one read may wait.
    const TIMEOUT: Duration = Duration::from_secs(60);
    /// How often a download says how far it is.
    const PROGRESS: u64 = 64 << 20;

    /// One piece: the store's own when it holds that pin already, else fetched from its address, hashed as it comes and kept only at
    /// its pin.
    pub fn take(&self, want: &CopyWant) -> Result<CopyPiece, String> {
        let piece = |bytes: u64| CopyPiece {
            kind: want.kind,
            name: want.name.clone(),
            url: Some(want.url.clone()),
            sha256: want.sha256.clone(),
            bytes,
            facts: Map::new(),
        };
        if let Some(meta) = fs::metadata(self.store.piece(&want.sha256)).ok().filter(fs::Metadata::is_file) {
            self.job.say(&format!("{}: kept already, sha256/{}", want.name, want.sha256));
            return Ok(piece(meta.len()));
        }
        let arrived = self.store.incoming()?;
        let fetched = self.download(&want.url, &[], &arrived);
        let (sha256, bytes) = match fetched {
            Ok(fetched) => fetched,
            Err(why) => {
                // What did not come whole is not kept.
                drop(fs::remove_file(&arrived));
                return Err(format!("{} was not fetched: {why}", want.name));
            }
        };
        if sha256 != want.sha256 {
            drop(fs::remove_file(&arrived));
            return Err(format!("{}: its SHA-256 is {sha256}, the package pins {}: it was not kept", want.name, want.sha256));
        }
        self.store.keep(&arrived, &sha256)?;
        self.job.say(&format!("{}: its SHA-256 is the pinned one; kept as sha256/{sha256}", want.name));
        Ok(piece(bytes))
    }

    /// A piece a scout made, taken from it at `url`, asked with `fields`: kept only when what came is what the scout said, its SHA-256
    /// and its size.
    pub fn take_made(&self, url: &str, fields: &[(&str, String)], made: &MadePiece) -> Result<CopyPiece, String> {
        let arrived = self.store.incoming()?;
        let fetched = self.download(url, fields, &arrived).and_then(|(sha256, bytes)| {
            if sha256 == made.sha256 && bytes == made.bytes {
                Ok(sha256)
            } else {
                Err(format!("{bytes} bytes of SHA-256 {sha256} came, the scout said {} of {}", made.bytes, made.sha256))
            }
        });
        let sha256 = match fetched {
            Ok(sha256) => sha256,
            Err(why) => {
                // What did not come as it was said is not kept.
                drop(fs::remove_file(&arrived));
                return Err(format!("{} was not taken from the scout: {why}", made.name));
            }
        };
        self.store.keep(&arrived, &sha256)?;
        self.job.say(&format!("{}: its SHA-256 is the one the scout said; kept as sha256/{sha256}", made.name));
        Ok(CopyPiece {
            kind: made.kind,
            name: made.name.clone(),
            url: made.url.clone(),
            sha256,
            bytes: made.bytes,
            facts: made.facts.clone(),
        })
    }

    /// The bytes at `url`, asked with `fields`, into `file`: their SHA-256 and their count. Refused before the first byte when their
    /// length, said, does not fit; stopped at the byte that passes the limit when it was not said.
    fn download(&self, url: &str, fields: &[(&str, String)], file: &Path) -> Result<(String, u64), String> {
        self.job.say(&format!("fetching {url}"));
        let mut answer = self.http.following_with(url, fields, Self::TIMEOUT).map_err(|error| error.to_string())?;
        let said: Option<u64> = answer.head.headers.get("Content-Length").and_then(|length| length.trim().parse().ok());
        let room = self.room(said)?;
        let mut output = fs::File::create(file).map_err(|error| format!("{}: {error}", file.display()))?;
        let (mut digest, mut block, mut fetched, mut told) = (Sha256::new(), vec![0u8; 1 << 20], 0u64, 0u64);
        loop {
            let count = answer.body.read(&mut block).map_err(|error| error.to_string())?;
            let Some(part) = block.get(..count).filter(|_| count != 0) else {
                break;
            };
            fetched += count as u64;
            if fetched > room {
                return Err(format!("it passed {} and is still coming: {}", SizeWords::of(room), self.over()));
            }
            output.write_all(part).map_err(|error| format!("{}: {error}", file.display()))?;
            digest.update(part);
            if fetched - told >= Self::PROGRESS {
                told = fetched;
                self.job.say(&Self::progress(fetched, said));
            }
        }
        if let Some(said) = said.filter(|said| *said != fetched) {
            return Err(format!("{} came of the {} said", SizeWords::of(fetched), SizeWords::of(said)));
        }
        self.job.say(&Self::progress(fetched, said));
        Ok((digest.hex(), fetched))
    }

    /// How many bytes a piece may take: what the limit leaves beside the copies kept, and no more than the disk has free. A length said
    /// that does not fit is refused at once.
    fn room(&self, said: Option<u64>) -> Result<u64, String> {
        let left = self.store.limit().saturating_sub(self.store.used());
        let room = self.store.free().map_or(left, |free| free.min(left));
        match said {
            Some(length) if length > left => Err(format!("it takes {}: {}", SizeWords::of(length), self.over())),
            Some(length) if length > room => Err(format!(
                "it takes {} and the disk of {} has {} free",
                SizeWords::of(length),
                self.store.root().display(),
                SizeWords::of(room)
            )),
            _ => Ok(room),
        }
    }

    fn over(&self) -> String {
        format!(
            "the copies kept take {} of their limit of {} (CARAVAN_ENGINE_COPIES_LIMIT_GIB)",
            SizeWords::of(self.store.used()),
            SizeWords::of(self.store.limit())
        )
    }

    fn progress(fetched: u64, said: Option<u64>) -> String {
        match said {
            Some(total) => format!("fetched {} of {}", SizeWords::of(fetched), SizeWords::of(total)),
            None => format!("fetched {}", SizeWords::of(fetched)),
        }
    }
}
