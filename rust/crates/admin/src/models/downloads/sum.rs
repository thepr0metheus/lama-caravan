//! What a file's source publishes for it (#352): its size, and its checksum by the algorithm the source names. A download that carries
//! one is put into the library only once its bytes read to both, and a file already at its place counts only once it reads to both too.
//! The numbers are the source's own, as a table of the caravan writes them down with the algorithm and the source they came from
//! (`engines/moonshine/moonshine_models.json`): nothing here computes one to stand in for a number the source did not give, and a row
//! that gives none is refused, not let through unchecked.

use net::{Base64Std, Crc32c, Md5, Sha1Stream, Sha256};
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;

/// A checksum, by the algorithm its source names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceCheck {
    /// CRC32C: base64 of its four big-endian bytes, as moonshine's catalog and Google Cloud Storage write it.
    Crc32c(String),
    /// MD5: 32 lower-case hexadecimal digits, as a single-part ETag gives it.
    Md5(String),
    /// SHA-256 of the content: 64 lower-case hexadecimal digits, as Hugging Face gives a file in Git LFS (`lfs.oid`).
    Sha256(String),
    /// SHA-1 of Git's blob header `blob <size>\0` and the content: the object id Git and Hugging Face give a file outside LFS
    /// (`oid`), 40 lower-case hexadecimal digits. It is not the SHA-1 of the content alone. SHA-1 can be forged by a collision:
    /// it tells a damaged or another file from the source's, not a file made to collide.
    GitBlobSha1(String),
}

impl SourceCheck {
    /// The checksum a row says, `{"algorithm": …, "value": …}`; refused in words where it names none, names an
    /// algorithm the caravan does not read, or a value that is not one of its algorithm.
    pub fn read(said: Option<&Value>) -> Result<Self, String> {
        let Some(said) = said.filter(|said| !said.is_null()) else {
            return Err("its source gives no checksum, so it cannot be checked".to_string());
        };
        let value = said.get("value").and_then(Value::as_str);
        match (said.get("algorithm").and_then(Value::as_str), value) {
            (None, _) => Err("its checksum names no algorithm, so it cannot be checked".to_string()),
            (Some("crc32c"), Some(value)) if Base64Std::decode(value).is_some_and(|bytes| bytes.len() == 4) => {
                Ok(Self::Crc32c(value.to_string()))
            }
            (Some("md5"), Some(value)) if Self::lower_hex(value, 32) => Ok(Self::Md5(value.to_string())),
            (Some("sha256"), Some(value)) if Self::lower_hex(value, 64) => Ok(Self::Sha256(value.to_string())),
            (Some("git-blob-sha1"), Some(value)) if Self::lower_hex(value, 40) => Ok(Self::GitBlobSha1(value.to_string())),
            (Some(algorithm @ ("crc32c" | "md5" | "sha256" | "git-blob-sha1")), _) => {
                Err(format!("its {algorithm} checksum is not one: {said}, so it cannot be checked"))
            }
            (Some(algorithm), _) => {
                Err(format!("its checksum is by «{algorithm}», which the caravan does not read, so it cannot be checked"))
            }
        }
    }

    fn lower_hex(value: &str, length: usize) -> bool {
        value.len() == length && value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    }

    /// The algorithm, as a row names it.
    pub fn algorithm(&self) -> &'static str {
        match self {
            Self::Crc32c(_) => "crc32c",
            Self::Md5(_) => "md5",
            Self::Sha256(_) => "sha256",
            Self::GitBlobSha1(_) => "git-blob-sha1",
        }
    }

    fn value(&self) -> &str {
        match self {
            Self::Crc32c(value) | Self::Md5(value) | Self::Sha256(value) | Self::GitBlobSha1(value) => value,
        }
    }

    /// The checksum as a row and a manifest say it, and `read` reads it back.
    pub fn said(&self) -> Value {
        json!({"algorithm": self.algorithm(), "value": self.value()})
    }

    /// The checksum of what `source` gives, to its end, by this algorithm, written as the source writes it; and how many bytes it gave.
    /// `bytes` is the size the source gives: a Git blob's header says it before the content, and a read of another length is refused
    /// by its size before its checksum is compared.
    fn of(&self, source: &mut impl Read, bytes: u64) -> std::io::Result<(u64, String)> {
        let mut running = match self {
            Self::Crc32c(_) => Running::Crc32c(Crc32c::new()),
            Self::Md5(_) => Running::Md5(Md5::new()),
            Self::Sha256(_) => Running::Sha256(Sha256::new()),
            Self::GitBlobSha1(_) => Running::GitBlobSha1(Sha1Stream::git_blob(bytes)),
        };
        let mut buffer = vec![0u8; SourceSum::CHUNK];
        let mut read = 0u64;
        loop {
            let count = source.read(&mut buffer)?;
            let Some(piece) = buffer.get(..count).filter(|piece| !piece.is_empty()) else { break };
            running.update(piece);
            read += count as u64;
        }
        Ok((read, running.finish()))
    }
}

/// A checksum under way, by the algorithm of its `SourceCheck`.
enum Running {
    Crc32c(Crc32c),
    Md5(Md5),
    Sha256(Sha256),
    GitBlobSha1(Sha1Stream),
}

impl Running {
    fn update(&mut self, piece: &[u8]) {
        match self {
            Self::Crc32c(sum) => sum.update(piece),
            Self::Md5(sum) => sum.update(piece),
            Self::Sha256(sum) => sum.update(piece),
            Self::GitBlobSha1(sum) => sum.update(piece),
        }
    }

    /// The checksum, written as its source writes it.
    fn finish(self) -> String {
        match self {
            Self::Crc32c(sum) => sum.base64(),
            Self::Md5(sum) => sum.hex(),
            Self::Sha256(sum) => sum.hex(),
            Self::GitBlobSha1(sum) => sum.hex(),
        }
    }
}

/// How a file failed its source's sum, in the words of the /hf page's check of content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SumFlaw {
    /// Another size than the source's.
    Size {
        /// The size the file has.
        read: u64,
        /// The size the source gives.
        said: u64,
    },
    /// The size is the source's, the checksum is not.
    Checksum {
        /// The checksum's algorithm.
        algorithm: &'static str,
        /// What the file reads to.
        read: String,
        /// What the source gives.
        said: String,
    },
    /// The file did not read, in the system's words.
    Unreadable(String),
}

impl SumFlaw {
    /// The state a file of it is in, as the check of content names it (`CheckpointFile::STATES`).
    pub fn state(&self) -> &'static str {
        match self {
            Self::Size { .. } => "wrong-size",
            Self::Checksum { .. } => "differs",
            Self::Unreadable(_) => "unreadable",
        }
    }

    /// What differs, both figures.
    pub fn words(&self) -> String {
        match self {
            Self::Size { read, said } => format!("{read} bytes, its source gives {said}"),
            Self::Checksum { algorithm, read, said } => {
                format!("{} {read}, its source gives {said}", algorithm.to_uppercase())
            }
            Self::Unreadable(why) => format!("it does not read: {why}"),
        }
    }
}

/// A file's size and checksum as its source publishes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSum {
    /// Its size in bytes.
    pub bytes: u64,
    /// Its checksum.
    pub check: SourceCheck,
}

impl SourceSum {
    const CHUNK: usize = 1 << 20;

    /// The sum a row says, `{"bytes": …, "checksum": {…}}`; refused in words where it gives no size or no checksum this can check by.
    pub fn read(row: &Value) -> Result<Self, String> {
        let check = SourceCheck::read(row.get("checksum"))?;
        let bytes = row
            .get("bytes")
            .and_then(Value::as_u64)
            .filter(|bytes| *bytes > 0)
            .ok_or_else(|| "its source gives no size, so it cannot be checked".to_string())?;
        Ok(Self { bytes, check })
    }

    /// The sum a manifest kept beside a partial: none where it kept none, as for a hub's file or an import by link. One kept that does
    /// not read is refused: a resume without it would put the file into the library unchecked.
    pub fn kept(said: Option<&Value>) -> Result<Option<Self>, String> {
        match said {
            None | Some(Value::Null) => Ok(None),
            Some(row) => Self::read(row).map(Some).map_err(|why| format!("the sum its manifest keeps does not read: {why}")),
        }
    }

    /// The sum as a manifest keeps it, and `read` reads it back.
    pub fn said(&self) -> Value {
        json!({"bytes": self.bytes, "checksum": self.check.said()})
    }

    /// Whether the file at `path` is the source's file: its size first, then its checksum over every byte.
    pub fn verify(&self, path: &Path) -> Result<(), SumFlaw> {
        let unreadable = |error: std::io::Error| SumFlaw::Unreadable(error.to_string());
        let size = std::fs::metadata(path).map_err(unreadable)?.len();
        if size != self.bytes {
            return Err(SumFlaw::Size { read: size, said: self.bytes });
        }
        let mut file = std::fs::File::open(path).map_err(unreadable)?;
        let (read, value) = self.check.of(&mut file, self.bytes).map_err(unreadable)?;
        if read != self.bytes {
            return Err(SumFlaw::Size { read, said: self.bytes });
        }
        if value != self.check.value() {
            return Err(SumFlaw::Checksum {
                algorithm: self.check.algorithm(),
                read: value,
                said: self.check.value().to_string(),
            });
        }
        Ok(())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;
