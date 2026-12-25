//! What the library has for a copy here (issue #763). A scout sees its own disk alone: whether a model was deleted from the library, moved in it
//! or is only out of reach for a minute, the controller says, asked by the copy's path and its bytes. Where it says no word this scout knows,
//! nobody can tell, and the copy stays.

use super::{ModelFetcher, Wanted};
use crate::http_client::{HttpAnswer, HttpError, InTurns};
use crate::log::Log;
use net::Sha256;
use rules::{Pieces, Unpaired};
use serde_json::Value;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::time::Duration;
use wire::{AnswerHead, Percent};

/// A file of the library, as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LibraryFile {
    /// Where its bytes are asked for.
    pub(super) url: String,
    /// Its mark. Another file has another; the same file may get another too, when its disk gets a new number or its rights change.
    pub(super) mark: String,
    pub(super) bytes: u64,
}

impl LibraryFile {
    /// The field of an answer's head that says its mark.
    const MARK: &'static str = "X-Caravan-Source";

    /// Reopen the same URL for just the first byte, without asking for the pieces or checking a header again.
    /// The controller's mark identifies the open file. A missing mark, a new one or another length proves nothing.
    pub(super) fn confirmed(&self, models: &ModelFetcher, go_on: &dyn Fn() -> bool) -> bool {
        let mut fields = models.token_fields();
        fields.push(("Range", "bytes=0-0".to_string()));
        let turns = Wanted::turns(Duration::from_secs(2), go_on);
        let Ok(answer) = models.http.get_in_turns(&self.url, &fields, turns) else { return false };
        Self::named(&answer.head, self.url.clone()).as_ref() == Some(self)
    }

    /// The file an answer with its first byte names.
    fn named(head: &AnswerHead, url: String) -> Option<Self> {
        let mark = head.headers.get(Self::MARK).filter(|mark| !mark.is_empty())?;
        let bytes = head.headers.get("Content-Range")?.strip_prefix("bytes 0-0/")?.parse().ok()?;
        Some(Self { url, mark, bytes })
    }
}

/// A copy here, as the library is asked about it.
#[derive(Clone, Copy)]
pub(super) struct Asked<'a> {
    /// The name it has in this cache: the library knows it by that.
    pub(super) named: &'a Path,
    /// Where its bytes lie: one that stands aside for its last question lies there by another name.
    pub(super) lies: &'a Path,
    pub(super) bytes: u64,
}

impl Asked<'_> {
    /// The digest of its pieces, as the controller makes that of the library's file.
    fn pieces(&self) -> io::Result<String> {
        let file = File::open(self.lies)?;
        Pieces::of(self.bytes, |piece, from| file.read_exact_at(piece, from), Sha256::of)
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
    pub(super) fn nowhere(body: &str) -> Self {
        let read = |said: Value| {
            let word = Unpaired::read(said.get(Unpaired::FIELD)?.as_str()?);
            let by = said.get(Unpaired::NEEDED_BY).and_then(Value::as_array).into_iter().flatten();
            Some(Self::Nowhere(word, by.filter_map(|who| who.as_str().map(str::to_string)).collect()))
        };
        serde_json::from_str(body).ok().and_then(read).unwrap_or(Self::NoWord)
    }
}

/// What the library gives under the name of a copy. Whether the copy may go or change is decided by this, whoever asks: one rule for one file.
pub(super) enum Given {
    /// A file that stands for the copy. As long as the copy, it is the very file the copy was made of: its pieces are the copy's (`Pieces`). Of another length, it is known to be whole and to lie
    /// there for good, and it is not the copy cut short.
    Stands(LibraryFile),
    /// Another file, or one that is not known to be whole.
    Other,
    /// One that has not lain there for long enough: it may be written still.
    Written,
    /// None.
    Nothing,
    /// No answer that says it: an error, one that does not read, or one of a controller of before.
    NoWord,
    /// Nobody answers.
    Silence,
}

impl Given {
    /// What an answer that did not come well says of the file.
    pub(super) fn failed(error: &HttpError) -> Self {
        match error {
            // A library that did not answer the controller may have it.
            HttpError::Status(404, body) if matches!(Said::nowhere(body), Said::Nowhere(Unpaired::Unknown, _)) => Self::NoWord,
            HttpError::Status(404, _) => Self::Nothing,
            // Its first byte was asked for, and it has none.
            HttpError::Status(416, _) => Self::Other,
            error if error.is_silence() => Self::Silence,
            _ => Self::NoWord,
        }
    }
}

impl ModelFetcher {
    /// How long one answer of the library may be silent: the controller reads every library to its end before it says that none has a file.
    pub(super) const SILENCE: Duration = Duration::from_secs(30);

    /// Asks for the first byte of the library's file of the name `path` has in this cache, and about the copy here, which has so many `bytes`; `pair_only`: whether nobody wants to know what may
    /// become of a copy with no pair. The file's own address, and the answer. `None`: there is no controller to ask, or no such name.
    fn first_byte<'a>(
        &self,
        path: &Path,
        bytes: u64,
        pair_only: bool,
        go_on: &'a dyn Fn() -> bool,
    ) -> Option<(String, Result<HttpAnswer<InTurns<'a>>, HttpError>)> {
        let raw = path.strip_prefix(self.cache_dir()).ok().and_then(Path::to_str)?;
        let url = format!("{}/api/models/download?path={}", self.controller(raw).ok()?, Percent::encode_path(raw));
        let mut fields = self.token_fields();
        fields.push(("Range", "bytes=0-0".to_string()));
        let alone = if pair_only { format!("&{}=1", Unpaired::PAIR_ONLY) } else { String::new() };
        let asked = format!("{url}&{}={bytes}{alone}", Unpaired::COPY_BYTES);
        let answer = self.http.get_in_turns(&asked, &fields, Wanted::turns(Self::SILENCE, go_on));
        Some((url, answer))
    }

    /// What the library gives under the name of `copy`. One question, and no more of the file than its pieces: the controller has read those of its own.
    pub(super) fn given(&self, copy: &Asked<'_>, go_on: &dyn Fn() -> bool) -> Given {
        let Some((url, answer)) = self.first_byte(copy.named, copy.bytes, true, go_on) else { return Given::NoWord };
        let answer = match answer {
            Ok(answer) => answer,
            Err(error) => return Given::failed(&error),
        };
        let says = |field: &str, word: &str| answer.head.headers.get(field).is_some_and(|said| said == word);
        let Some(file) = LibraryFile::named(&answer.head, url) else { return Given::NoWord };
        if says(Unpaired::AT_REST, Unpaired::NO) {
            return Given::Written;
        }
        if file.bytes == copy.bytes {
            // A controller of before says none, nor does one that could not read a piece of its file.
            let Some(there) = answer.head.headers.get(Pieces::HEAD) else { return Given::NoWord };
            return match copy.pieces() {
                Ok(here) if here == there => Given::Stands(file),
                Ok(_) => Given::Other,
                Err(error) => {
                    Log::line(&format!("[llama-node] the copy here does not read: {} — {error}", copy.lies.display()));
                    Given::NoWord
                }
            };
        }
        if says(Unpaired::HEAD, Unpaired::GoesFirst.word()) {
            return Given::Stands(file);
        }
        // One that has no header proves nothing by lying there at rest: half of it does the same.
        if !says(Unpaired::SETTLED, Unpaired::YES) {
            return Given::Other;
        }
        match self.is_cut(&file, copy, go_on) {
            Ok(false) => Given::Stands(file),
            Ok(true) => Given::Other,
            Err(given) => given,
        }
    }

    /// Whether the library's `file` is the beginning of the copy and no more: it was cut short there. Another version, a shorter one too, differs from the copy somewhere, and is read up
    /// to there. `Err`: that was not found out.
    fn is_cut(&self, file: &LibraryFile, copy: &Asked<'_>, go_on: &dyn Fn() -> bool) -> Result<bool, Given> {
        if file.bytes >= copy.bytes {
            return Ok(false);
        }
        // Nothing at all is the beginning of anything.
        let Some(last) = file.bytes.checked_sub(1) else { return Ok(true) };
        let here = BufReader::new(File::open(copy.lies).map_err(|_| Given::NoWord)?);
        let mut fields = self.token_fields();
        fields.push(("Range", format!("bytes=0-{last}")));
        let answer = self.http.get_in_turns(&file.url, &fields, Wanted::turns(Self::SILENCE, go_on));
        let answer = answer.map_err(|error| Given::failed(&error))?;
        if answer.head.headers.get(LibraryFile::MARK).as_deref() != Some(file.mark.as_str()) {
            return Err(Given::NoWord);
        }
        let mut same = 0;
        for bytes in here.bytes().zip(BufReader::new(answer.body.take(file.bytes)).bytes()) {
            match bytes {
                (Ok(ours), Ok(theirs)) if ours == theirs => same += 1,
                (Ok(_), Ok(_)) => return Ok(false),
                _ => return Err(Given::NoWord),
            }
        }
        // One that broke off before its end, though no byte differed, says nothing.
        if same == file.bytes { Ok(true) } else { Err(Given::NoWord) }
    }

    /// What the library has for the copy at `path`, of `bytes`.
    pub(super) fn pair_of(&self, path: &Path, bytes: u64, go_on: &dyn Fn() -> bool) -> Said {
        let Some((url, answer)) = self.first_byte(path, bytes, false, go_on) else { return Said::NoWord };
        match answer {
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
