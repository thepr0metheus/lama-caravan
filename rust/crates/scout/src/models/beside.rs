//! How the library's files take the place of copies here (#770). They are brought beside the copies, the controller is asked about them once more, and only then do they take their names: all of a
//! model at once, or none of it. A start that is stopped on the way, and a library that goes silent or loses a file meanwhile, leave the copies as they were.

use super::ModelFetcher;
use super::fetch::Fetch;
use super::last_copy::{Pair, Round};
use super::pace::RetryDelays;
use super::pair::{Asked, LibraryFile};
use super::shared::Writer;
use crate::errors::AppError;
use crate::log::Log;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// The library's files of a model, each by the name it is asked for by, and the listing of one that is a folder. All of them were whole and at rest when the controller was asked.
#[derive(Debug)]
pub(super) struct Newer {
    pub(super) files: BTreeMap<String, LibraryFile>,
    pub(super) listing: Option<Value>,
}

impl Newer {
    /// Whether the library has the same ones that it had `before`.
    fn is_as(&self, before: &Self) -> bool {
        let is_same_folder = match (&self.listing, &before.listing) {
            (Some(now), Some(then)) => ModelFetcher::lists_the_same(now, then),
            (now, then) => now.is_none() && then.is_none(),
        };
        is_same_folder && self.files == before.files
    }
}

/// A file that comes in place of a copy: its name in the cache, what the progress calls it, and who writes it.
pub(super) struct Coming<'a> {
    pub(super) raw: &'a str,
    pub(super) label: String,
    pub(super) writer: Writer<'a>,
}

/// New files of a model beside the ones that lie here, until all of them came. Those that got no name go with this.
struct Beside<'a> {
    models: &'a ModelFetcher,
    /// Where each is written, whose name it takes, and its mark in the library.
    files: Vec<(PathBuf, PathBuf, Option<String>)>,
}

impl Beside<'_> {
    fn brings(&mut self, coming: &Coming<'_>) -> Result<(), AppError> {
        let local = self.models.cache_dir().join(coming.raw);
        let temporary = self.models.free_halfway(&local)?;
        self.models.flying(&temporary, true);
        // On the list before its first byte: whatever ends the copy, the file goes with this.
        self.files.push((temporary.clone(), local.clone(), None));
        let source = self.models.brought(coming.raw, &local, &temporary, &coming.label, &coming.writer, true)?;
        if let Some((_, _, mark)) = self.files.last_mut() {
            *mark = source;
        }
        Ok(())
    }

    /// The first part takes its name last: a start that finds the old one there still knows by its size that a newer model is to come.
    fn take_their_names(mut self) -> Result<(), AppError> {
        while let Some((temporary, local, source)) = self.files.last() {
            self.models.named(local, temporary, source.clone(), true)?;
            self.models.flying(temporary, false);
            self.files.pop();
        }
        Ok(())
    }
}

impl Drop for Beside<'_> {
    fn drop(&mut self) {
        for (temporary, _, _) in &self.files {
            // What cannot be removed was never written.
            drop(fs::remove_file(temporary));
            self.models.downloaded.forget(temporary);
            self.models.flying(temporary, false);
        }
    }
}

impl ModelFetcher {
    /// The library's files `to` of the model `raw` brought in place of the copies here. False: these stay, and the start was told why.
    pub(super) fn replaced(&self, raw: &str, to: &Newer, files: &[Coming<'_>], fetch: &Fetch) -> Result<bool, AppError> {
        let Some(first) = files.first() else { return Ok(false) };
        let mut beside = Beside { models: self, files: Vec::new() };
        for coming in files {
            beside.brings(coming)?;
        }
        let names: Vec<String> = files.iter().map(|coming| coming.raw.to_string()).collect();
        let is_so = self.is_still_there(raw, to, &|round| self.newer_files(&names, round), &first.writer, fetch)?;
        if is_so {
            beside.take_their_names()?;
        }
        Ok(is_so)
    }

    /// Brings the library's file in place of a copy that lies here without the rest of its model, or that came by itself into a folder a start wants whole now. It is the last copy no less than a whole
    /// model is, and goes by the same rule. False: it stays, and the start was told why.
    pub(super) fn brought_over(&self, coming: Coming<'_>, fetch: &Fetch) -> Result<bool, AppError> {
        let raw = coming.raw;
        let go_on = || coming.writer.goes_on();
        let round = Round::new(self, Self::START_ASKS, &go_on);
        let local = self.cache_dir().join(raw);
        match round.replacement(&Asked { named: &local, lies: &local, bytes: Self::size_of(&local) }) {
            Ok(file) => {
                let to = Newer { files: BTreeMap::from([(raw.to_string(), file)]), listing: None };
                Log::line(&format!("[llama-node] {raw}: the copy here is not the library's file — bringing it again"));
                self.replaced(raw, &to, &[coming], fetch)
            }
            Err(why) => {
                fetch.wanted.check()?;
                fetch.told.hears(&self.one_copy_words(raw, fetch.hint.as_ref(), why, &round));
                Ok(false)
            }
        }
    }

    /// Whether the library has the very files that were copied, whole and at rest, as `now` asks it: one that was written into meanwhile is no copy of anything. A controller that is being restarted just
    /// then is asked again, after the rests of a copy between its tries. Whoever else waits for these files needs the answer, though the start that brought them was stopped (`writer`).
    pub(super) fn is_still_there(
        &self,
        raw: &str,
        before: &Newer,
        now: &dyn Fn(&Round<'_>) -> Result<Newer, Pair>,
        writer: &Writer<'_>,
        fetch: &Fetch,
    ) -> Result<bool, AppError> {
        let go_on = || writer.goes_on();
        let mut rests = RetryDelays::ALL.iter();
        let why = loop {
            match now(&Round::new(self, Self::START_ASKS, &go_on)) {
                Ok(now) if now.is_as(before) => return Ok(true),
                Err(Pair::Unsaid) => {}
                _ => break "the library's files changed while they were copied",
            }
            if !rests.next().is_some_and(|rest| writer.rests(*rest)) {
                break "the library did not say whether what was copied is whole";
            }
        };
        fetch.wanted.check()?;
        fetch.told.hears(&format!("{raw}: {why} — the assembly runs from the copy here"));
        Ok(false)
    }
}
