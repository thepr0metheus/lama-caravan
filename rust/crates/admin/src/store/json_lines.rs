//! A file of records, one JSON object a line, only ever appended to: what the journal of actions (`store/journal.rs`, issue #488) and the
//! journal of the assemblies' runs (`store/run_journal.rs`, #737) both stand on.
//!
//! Its owner's rights alone; a record is one whole line. A line that a loss of power tore is counted on reading and hides none of its neighbours,
//! and the next record is never joined to it. How long the file grows, who writes to it and what is done with a refusal is each journal's own.

use files::AtomicFile;
use rules::PythonJson;
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind, Seek, SeekFrom, Write};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::Path;

/// One read of the file. A failed one keeps the complete records that preceded the failure.
#[derive(Default)]
pub struct Reading {
    /// Complete records in file order.
    pub records: Vec<Value>,
    /// Lines that could not be decoded.
    pub unreadable: usize,
    /// How many of `records` stand before the last of those lines; none where every line was decoded.
    torn: Option<usize>,
    /// Whether the file is longer than was asked for, and its beginning is not in here.
    pub cut: bool,
    /// An I/O failure, distinct from an empty or not yet created journal.
    pub failed: bool,
}

impl Reading {
    pub(super) fn from_reader(reader: impl BufRead) -> Self {
        let mut page = Self::default();
        for line in reader.split(b'\n') {
            let Ok(bytes) = line else {
                page.failed = true;
                break;
            };
            if bytes.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(record) if record.is_object() => page.records.push(record),
                _ => {
                    page.unreadable += 1;
                    page.torn = Some(page.records.len());
                }
            }
        }
        page
    }

    /// The records in their order, and none where the last line that could not be decoded stands among them.
    pub fn lines(&self) -> impl Iterator<Item = Option<&Value>> {
        let (before, after) = self.records.split_at(self.torn.unwrap_or(self.records.len()));
        before.iter().map(Some).chain(self.torn.map(|_| None)).chain(after.iter().map(Some))
    }
}

/// One such file.
pub struct JsonLines<'a> {
    /// Where it is.
    pub path: &'a Path,
}

impl JsonLines<'_> {
    /// What the file holds.
    pub fn read(&self) -> Reading {
        self.read_end(u64::MAX).unwrap_or(Reading { failed: true, ..Reading::default() })
    }

    /// What its last `most` bytes hold, from the first line that begins among them. `Err` for a file that is there and cannot be opened.
    pub fn read_end(&self, most: u64) -> std::io::Result<Reading> {
        let mut file = match File::open(self.path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Reading::default()),
            opened => opened?,
        };
        let before = file.metadata()?.len().saturating_sub(most);
        file.seek(SeekFrom::Start(before))?;
        let mut reader = BufReader::new(file);
        if before > 0 {
            reader.skip_until(b'\n')?;
        }
        Ok(Reading { cut: before > 0, ..Reading::from_reader(reader) })
    }

    /// `records` at the end of the file.
    pub fn append<'r>(&self, records: impl Iterator<Item = &'r Value>) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            drop(std::fs::create_dir_all(parent));
        }
        // Its owner alone: the records name accounts, repositories, machines and the words of failures.
        let mut file = std::fs::OpenOptions::new().create(true).append(true).read(true).mode(0o600).open(self.path)?;
        // A partial write can leave even a single byte without a newline. Never join the next record to it.
        let len = file.metadata()?.len();
        if len > 0 {
            let mut last = [0];
            file.read_exact_at(&mut last, len - 1)?;
            if last != *b"\n" {
                file.write_all(b"\n")?;
            }
        }
        file.write_all(Self::text(records).as_bytes())
    }

    /// The file with `records` in place of whatever it holds: it is the one or the other, whenever the power goes.
    pub fn replace<'r>(&self, records: impl Iterator<Item = &'r Value>) -> std::io::Result<()> {
        AtomicFile::write_private(self.path, Self::text(records).as_bytes())
    }

    fn text<'r>(records: impl Iterator<Item = &'r Value>) -> String {
        records.map(|record| format!("{}\n", PythonJson::compact(record))).collect()
    }
}
