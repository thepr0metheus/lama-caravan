//! What the library has for a copy here (issue #763). A scout sees its own disk alone: whether a model was deleted from the library, moved in it
//! or is only out of reach for a minute, the controller says, asked by the copy's path and its bytes. Where it says no word this scout knows,
//! nobody can tell, and the copy stays.

use super::{ModelFetcher, Wanted};
use crate::http_client::HttpError;
use rules::Unpaired;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;
use wire::{AnswerHead, Percent};

/// A file of the library, as it is now.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct LibraryFile {
    /// Where its bytes are asked for.
    pub(super) url: String,
    /// Its mark. Another file has another; the same file may get another too, when its disk gets a new number or its rights change.
    pub(super) mark: String,
    pub(super) bytes: u64,
}

impl LibraryFile {
    /// The file an answer with its first byte names.
    fn named(head: &AnswerHead, url: String) -> Option<Self> {
        let mark = head.headers.get("X-Caravan-Source").filter(|mark| !mark.is_empty())?;
        let bytes = head.headers.get("Content-Range")?.strip_prefix("bytes 0-0/")?.parse().ok()?;
        Some(Self { url, mark, bytes })
    }
}

/// The answer on one copy.
pub(super) enum Said {
    /// The library has a file of its name; the word is on a copy of other bytes.
    There(LibraryFile, Unpaired),
    /// No library has one: the word on the copy, and the assemblies it stays for.
    Nowhere(Unpaired, Vec<String>),
    /// Nothing a scout may act on: a controller of before, an answer that does not read.
    NoWord,
    /// An error in place of an answer: it says nothing of this copy, and the next time it may be another.
    Failed,
    /// Nobody answers.
    Silence,
}

impl Said {
    /// The word of an answer without a file.
    fn nowhere(body: &str) -> Self {
        let read = |said: Value| {
            let word = Unpaired::read(said.get(Unpaired::FIELD)?.as_str()?);
            let by = said.get(Unpaired::NEEDED_BY).and_then(Value::as_array).into_iter().flatten();
            Some(Self::Nowhere(word, by.filter_map(|who| who.as_str().map(str::to_string)).collect()))
        };
        serde_json::from_str(body).ok().and_then(read).unwrap_or(Self::NoWord)
    }
}

impl ModelFetcher {
    /// What the library has for the copy at `path`, of `bytes`.
    pub(super) fn pair_of(&self, path: &Path, bytes: u64, go_on: &dyn Fn() -> bool) -> Said {
        /// The controller reads every library to its end before it says that none has a file.
        const SILENCE: Duration = Duration::from_secs(30);
        let raw = path.strip_prefix(self.cache_dir()).ok().and_then(Path::to_str);
        let Some((raw, controller)) = raw.and_then(|raw| Some((raw, self.controller(raw).ok()?))) else { return Said::NoWord };
        let url = format!("{controller}/api/models/download?path={}", Percent::encode_path(raw));
        let mut fields = self.token_fields();
        fields.push(("Range", "bytes=0-0".to_string()));
        let asked = format!("{url}&{}={bytes}", Unpaired::COPY_BYTES);
        match self.http.get_in_turns(&asked, &fields, Wanted::turns(SILENCE, go_on)) {
            Ok(answer) => {
                // A controller that says no word on a copy of other bytes lets none go.
                let word = answer.head.headers.get(Unpaired::HEAD).map_or(Unpaired::Unknown, |word| Unpaired::read(&word));
                LibraryFile::named(&answer.head, url).map_or(Said::NoWord, |file| Said::There(file, word))
            }
            Err(HttpError::Status(404, body)) => Said::nowhere(&body),
            Err(error) if error.is_silence() => Said::Silence,
            Err(_) => Said::Failed,
        }
    }
}
