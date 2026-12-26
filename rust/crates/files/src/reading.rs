//! What a document's file says when it is read, and a file that is there and did not read. "There is no file" and "the file did not read" are two
//! answers: taken for one, a start that could not read the settings wrote an almost empty document over every assembly, alias and group. A file that was
//! there and is gone is of the second kind: only the program that saw it knows that (`FollowedFile`).

use rules::AppError;
use serde_json::{Map, Value};
use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// A file that is there and did not read, or was there and is gone. While it stands nothing is written over it or in its place, and what the document in
/// memory does not hold is unknown, not absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// The file's own name.
    pub file: String,
    /// Why, as the disk or the reader of JSON says it: a place in the file and never a word of it, for one of these files holds the API keys.
    pub why: String,
    /// The file is not broken: it was there since the program started, and is not there now.
    gone: bool,
}

/// The cause alone, for a line of a log.
impl fmt::Display for Unread {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "{} does not read ({})", self.file, self.why)
    }
}

impl Unread {
    /// The key of the refusal's words on the pages.
    pub const KEY: &'static str = "settingsUnread";
    /// The same for a file that is gone. Its way out is another: a caravan started again without the file takes it for one that never was, and begins
    /// with an empty list.
    pub const GONE: &'static str = "settingsGone";

    /// The file at `path`, not read because of `why`.
    pub fn of(path: &Path, why: String) -> Self {
        Self { file: path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()), why, gone: false }
    }

    /// The file at `path` that was there since the program started, and is not there now: renamed, or on a disk that went away.
    pub fn gone(path: &Path) -> Self {
        Self { gone: true, ..Self::of(path, "the file is not in its place".to_string()) }
    }

    /// What a person or an agent is told who asks for a change meanwhile: the file, the cause and the way out.
    pub fn refusal(&self) -> AppError {
        let Self { file, why, gone } = self;
        if *gone {
            let words = format!(
                "the caravan's settings file {file} is not in its place. Nothing is changed. Put the file back, and the caravan reads it by itself. \
                 Do not start the caravan again without the file: it would begin with an empty list"
            );
            return AppError::with_status(words, 409).said(Self::GONE, [("file", file.as_str())]);
        }
        let words = format!(
            "the caravan did not read its settings file {file} ({why}). Nothing is changed. Repair the file and start the caravan again, or load a \
             settings file on the System page"
        );
        AppError::with_status(words, 409).said(Self::KEY, [("file", file.as_str()), ("why", why.as_str())])
    }

    /// What a machine is told that asks of a build the document in memory lacks. Not that there is none: its scout would forget the build. A scout
    /// reads a 503 as a controller that does not answer, and goes by the last word it heard.
    pub fn no_word(&self) -> AppError {
        AppError::with_status(
            format!(
                "the caravan did not read its settings file {} ({}): it cannot say whether there is such a build",
                self.file, self.why
            ),
            503,
        )
    }
}

/// A document, and the text its file holds.
pub type Written = (Map<String, Value>, String);

/// What the file said.
#[derive(Debug)]
pub enum Reading {
    /// There is no file: a first start, to a program that has not seen it.
    Absent,
    /// The document, and the text the file holds.
    Read(Map<String, Value>, String),
    /// The file is no document: its text is broken, or it is empty. Reading it again says the same.
    Broken(String),
    /// The file is there and was not given. It may be in a moment.
    Refused(String),
}

impl Reading {
    /// The file at `path`, read now.
    pub fn of(path: &Path) -> Self {
        match fs::read(path) {
            Ok(raw) => Self::said(raw),
            // A link whose end is not there is a file that is somewhere, on a disk not mounted yet: its name stands in the folder.
            Err(error) if error.kind() == ErrorKind::NotFound && fs::symlink_metadata(path).is_err() => Self::Absent,
            Err(error) => Self::Refused(error.to_string()),
        }
    }

    /// What the bytes of a file say.
    pub fn said(raw: Vec<u8>) -> Self {
        if raw.is_empty() {
            return Self::Broken("the file is empty".to_string());
        }
        match serde_json::from_slice(&raw) {
            Ok(Value::Object(document)) => {
                String::from_utf8(raw).map_or_else(|error| Self::Broken(error.to_string()), |text| Self::Read(document, text))
            }
            Ok(_) => Self::Broken("the file holds no JSON object".to_string()),
            Err(error) => Self::Broken(error.to_string()),
        }
    }

    /// The document and its text; none for no file. The file at `path` that is there and did not read is the error: nobody writes over it.
    pub fn document(self, path: &Path) -> Result<Option<Written>, Unread> {
        match self {
            Self::Absent => Ok(None),
            Self::Read(document, text) => Ok(Some((document, text))),
            Self::Broken(why) | Self::Refused(why) => Err(Unread::of(path, why)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// «Repair the file and start the caravan again», said of a file that is gone, is how its list is lost: a start without it begins with an empty one.
    #[test]
    fn a_file_that_is_gone_is_put_back_and_no_start_is_advised() {
        let path = Path::new("/data/config/agent-proxies.json");
        let (broken, gone) = (Unread::of(path, "the file is empty".to_string()).refusal(), Unread::gone(path).refusal());
        assert!(broken.message.contains("Repair the file and start the caravan again"), "{}", broken.message);
        assert!(gone.message.contains("Put the file back") && gone.message.contains("Do not start the caravan again without"));
        assert!(!gone.message.contains("and start the caravan again"), "{}", gone.message);
        assert_eq!((broken.status, gone.status), (409, 409));
        let said = gone.said.unwrap();
        assert_eq!((said.key, said.params["file"].as_str()), (Unread::GONE, "agent-proxies.json"));
        assert_ne!(broken.said.unwrap().key, said.key, "the pages have words of their own for each");
    }
}
