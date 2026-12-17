//! A program's standard error kept under a size, when it is a file (issue #113).
//!
//! Under systemd a program's standard error is the journal's socket, and the journal keeps its own size. A launchd agent's on a Mac is a plain
//! file that launchd writes on and never cuts (rust/crates/scout/install.sh, `StandardErrorPath`), and the scout says a line for every request
//! it answers: about half a megabyte a day of the controller's polling alone, two hundred megabytes a year. So the program looks at its own
//! standard error. Past its most, the file is cut back to nothing, and the cut is said in it: a reader finds where what came before went. A
//! terminal, a pipe and a socket are left as they are.

use crate::log::Log;
use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::os::fd::AsFd;
use std::time::Duration;

/// What one look found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    /// A file at its most or under it: left as it is.
    Kept,
    /// No file at all: the journal's socket, a pipe, a terminal. Not this program's to keep.
    NotAFile,
    /// A file past its most, cut back to nothing: how many bytes it held.
    Cut(u64),
    /// It could not be looked at or cut, in the system's words.
    Unknown(String),
}

/// The standard error, kept under its most.
pub struct LogCap {
    most: u64,
    /// Whether a look that could not be done was said already: once a run, not every pass.
    told_unknown: bool,
}

impl LogCap {
    /// Sixteen MiB: about a month of a quiet Mac's lines.
    pub const MOST: u64 = 16 << 20;
    /// How often the standard error is looked at. The first look is at the start.
    pub const PERIOD: Duration = Duration::from_secs(600);

    /// A cap of `most` bytes.
    pub fn new(most: u64) -> Self {
        Self { most, told_unknown: false }
    }

    /// One look at `file`, the standard error or a stand-in of it, and the cut when it is past the most.
    pub fn look_at(&self, file: &File) -> Look {
        let facts = match file.metadata() {
            Ok(facts) => facts,
            Err(error) => return Look::Unknown(error.to_string()),
        };
        if !facts.is_file() {
            return Look::NotAFile;
        }
        if facts.len() <= self.most {
            return Look::Kept;
        }
        match Self::cut(file) {
            Ok(()) => Look::Cut(facts.len()),
            Err(error) => Look::Unknown(error.to_string()),
        }
    }

    /// Back to nothing, and the offset back to the start: a file opened without O_APPEND would write on at its old offset, after a hole as long
    /// as what was cut. The offset belongs to the open file, which the standard error shares with its copy here.
    fn cut(file: &File) -> std::io::Result<()> {
        file.set_len(0)?;
        let mut at = file;
        at.seek(SeekFrom::Start(0)).map(|_| ())
    }

    /// One look at this program's standard error. A cut is said in it; a look that could not be done is said once a run.
    pub fn look(&mut self) {
        let look = match std::io::stderr().as_fd().try_clone_to_owned() {
            Ok(copy) => self.look_at(&File::from(copy)),
            Err(error) => Look::Unknown(error.to_string()),
        };
        match look {
            Look::Cut(held) => Log::line(&format!(
                "[log] this log held {} MiB, past its {} MiB, and was cut here: the lines before this one are gone",
                held >> 20,
                self.most >> 20
            )),
            Look::Unknown(why) if !self.told_unknown => {
                self.told_unknown = true;
                Log::line(&format!("[log] the size of this log cannot be kept: {why}; it grows as long as it is written"));
            }
            Look::Kept | Look::NotAFile | Look::Unknown(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::path::PathBuf;

    fn place(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("caravan-log-cap-{name}-{}", std::process::id()));
        // absent-ok: a file left by a run that died, or none: either way it is made anew.
        drop(std::fs::remove_file(&path));
        path
    }

    #[test]
    fn a_log_at_its_most_is_kept() {
        let path = place("kept");
        let mut file = OpenOptions::new().create_new(true).append(true).open(&path).unwrap();
        file.write_all(&[b'x'; 100]).unwrap();
        assert_eq!(LogCap::new(100).look_at(&file), Look::Kept, "at its most, not past it");
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 100, "negative: nothing was cut");
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_log_past_its_most_is_cut_and_the_next_line_lands_at_its_start() {
        for append in [true, false] {
            let path = place(if append { "append" } else { "plain" });
            let mut file = OpenOptions::new().create_new(true).write(true).append(append).open(&path).unwrap();
            file.write_all(&[b'x'; 300]).unwrap();
            // The same open file, as the standard error and the copy `look` makes of it are.
            let stderr = file.try_clone().unwrap();
            assert_eq!(LogCap::new(100).look_at(&stderr), Look::Cut(300), "append={append}");
            file.write_all(b"the next line\n").unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), b"the next line\n", "append={append}: no hole where the cut lines were");
            std::fs::remove_file(&path).unwrap();
        }
    }

    #[test]
    fn a_pipe_is_not_this_program_s_to_keep() {
        let (_reader, writer) = std::io::pipe().unwrap();
        let pipe = File::from(writer.as_fd().try_clone_to_owned().unwrap());
        assert_eq!(
            LogCap::new(0).look_at(&pipe),
            Look::NotAFile,
            "negative: a cap of nothing does not touch a pipe or the journal's socket"
        );
    }
}
