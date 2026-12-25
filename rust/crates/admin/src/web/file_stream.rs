//! A large file answered as it is read, whole or the part a `Range` field asks for: a model a scout copies or reads in place. Read and
//! written a mebibyte at a time, never held whole: models are tens of gigabytes.

use super::Exchange;
use rules::{AppError, ByteRange};
use std::fs::{File, Metadata};
use std::io::{Read, Seek};
use std::path::Path;

/// The answering of one file.
pub struct FileStream;

impl FileStream {
    /// The head of an answer with a file of `whole` bytes in it: what a `Range` field asks, or all of it. (where it starts, how much) to
    /// send; `None` when nothing is. A part is how a machine with no copy reads a model (the scout's `LibraryView`), as a program asks for
    /// it. `said`: the fields that say what the file is.
    fn started(h: &mut Exchange<'_>, whole: u64, mut said: Vec<(&'static str, String)>) -> Option<(u64, u64)> {
        match ByteRange::of(h.field("Range").as_deref(), whole) {
            ByteRange::Whole => {
                said.push(("Content-Length", whole.to_string()));
                h.start(200, &said);
                Some((0, whole))
            }
            ByteRange::Part { from, to } => {
                said.push(("Content-Length", (to - from + 1).to_string()));
                said.push(("Content-Range", format!("bytes {from}-{to}/{whole}")));
                h.start(206, &said);
                Some((from, to - from + 1))
            }
            ByteRange::PastEnd => {
                h.start(416, &[("Content-Length", "0".to_string()), ("Content-Range", format!("bytes */{whole}"))]);
                None
            }
        }
    }

    /// The open `file`, which lies at `target` as `lies` says, into the answer: 200 whole, 206 for a part, 416 past its end, with the fields `more` beside its own. What they say of it and what is
    /// sent are of one file, whatever takes its name meanwhile. A client gone ends the answer; a file that comes short of what its head said ends the connection, and the log says so.
    pub fn send(
        h: &mut Exchange<'_>,
        mut file: File,
        lies: &Metadata,
        target: &Path,
        more: Vec<(&'static str, String)>,
    ) -> Result<(), AppError> {
        use std::os::unix::fs::MetadataExt;
        // absent-ok: a file that was opened has a name.
        let name = target.file_name().unwrap_or_default().to_string_lossy();
        let (meta, whole) = (lies, lies.len());
        // A validator for this open file, not a digest of a multi-gigabyte body.
        let mut digest = net::Sha256::new();
        digest.update(
            format!("{}:{}:{}:{}:{}:{}", meta.dev(), meta.ino(), whole, meta.ctime(), meta.ctime_nsec(), meta.mtime_nsec())
                .as_bytes(),
        );
        let mut said = vec![
            ("X-Caravan-Source", digest.hex()),
            ("Content-Type", "application/octet-stream".to_string()),
            ("Content-Disposition", format!("attachment; filename=\"{name}\"")),
        ];
        said.extend(more);
        let Some((from, size)) = Self::started(h, whole, said) else {
            return Ok(());
        };
        file.seek(std::io::SeekFrom::Start(from)).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        let mut chunk = vec![0u8; 1 << 20];
        let mut sent = 0u64;
        while sent < size {
            let room = chunk.len().min(usize::try_from(size - sent).unwrap_or(usize::MAX));
            let read = file
                .read(chunk.get_mut(..room).unwrap_or_default())
                .map_err(|error| AppError::with_status(error.to_string(), 500))?;
            let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
                break;
            };
            h.write(bytes);
            if h.close {
                return Ok(());
            }
            sent += read as u64;
        }
        if sent != size {
            h.close = true;
            plumbing::Log::line(&format!("short read serving {}: {sent} of {size} bytes", target.display()));
        }
        Ok(())
    }
}
