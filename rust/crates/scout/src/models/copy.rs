//! One file from the controller to this disk: its tries, its progress, the pages it leaves. The copying part of `ModelFetcher`.

use crate::errors::AppError;
use crate::http_client::{HttpAnswer, HttpError, InTurns};
use crate::log::Log;
use crate::models::fetch::{Fetch, Whole};
use crate::models::fetcher::ModelFetcher;
use crate::models::pace::{CopyPace, RetryDelays, WrittenPages};
use crate::models::reservations::NoRoom;
use crate::models::shared::Writer;
use crate::models::wanted::{Caller, Wanted};
use rules::GroupCopies;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use wire::Percent;

impl ModelFetcher {
    const TRANSIENT: [&'static str; 7] = [
        "connection refused",
        "connection reset",
        "timed out",
        "temporarily unavailable",
        "incomplete download",
        "errno 111",
        "errno 104",
    ];
    const CHUNK: usize = 1 << 20;
    const PROGRESS_STEP: i64 = 32 << 20;
    const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(3600);
    /// How long a look for room waits for a controller that says nothing: it asks again.
    const LOOK_TIMEOUT: Duration = Duration::from_secs(30);

    /// (what the copy here weighs, what the controller's file weighs) when the two differ: a file of another size is another file, as it is for reading in place (`in_place`). `None` for a copy
    /// that is not there, and for a hint that says no size: it says nothing to differ from.
    pub(super) fn copy_differs(&self, local: &Path, hint: Option<&Value>) -> Option<(u64, u64)> {
        let there = hint
            .filter(|hint| hint.is_object())
            .and_then(|hint| hint.get("size"))
            .and_then(Value::as_u64)
            .filter(|size| *size != 0)?;
        let here = fs::metadata(local).ok().filter(fs::Metadata::is_file)?.len();
        (here != there).then_some((here, there))
    }

    /// Fetches a model and its optional projector and draft together.
    pub fn download_all(
        &self,
        model: &str,
        projector: &str,
        draft: &str,
        use_cache: bool,
        caller: &Caller,
        hints: Option<&Value>,
    ) -> Result<(String, String, String), AppError> {
        let asked: Vec<String> =
            [model, projector, draft].into_iter().filter(|raw| !raw.is_empty()).map(str::to_string).collect();
        let mut rest = self.fetch_all(&asked, use_cache, caller, hints)?.into_iter();
        let first = rest.next().ok_or_else(|| AppError::new("no model to fetch"))?;
        // absent-ok: a file not asked for is "", as the caller reads it.
        let second = if projector.is_empty() { String::new() } else { rest.next().unwrap_or_default() };
        // absent-ok: as above.
        let third = if draft.is_empty() { String::new() } else { rest.next().unwrap_or_default() };
        Ok((first, second, third))
    }

    /// Every file a start names, each where this machine reads it, with progress for the WHOLE volume the start brings — every part of a split
    /// model, the projector and the draft together — so the cell's bar never falls back when the copy moves to the next file (issue #262).
    /// A llama cell's start asks by its three roles (`download_all`), a command cell's by the files the controller names (`modelFiles`): both
    /// bring one whole, so the plan is built here once. Each file's own place in that whole is handed to its fetch (`Fetch::plan`). The shelf
    /// is asked for the room of that whole before its first byte (`room_for_start`, issue #502). A start stopped meanwhile leaves at the next look,
    /// wherever it waits, and says nothing more on its card: that may be another start's by now (issue #763).
    pub fn fetch_all(
        &self,
        files: &[String],
        use_cache: bool,
        caller: &Caller,
        hints: Option<&Value>,
    ) -> Result<Vec<String>, AppError> {
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let hint_of = |raw: &str| hints.filter(|hints| hints.is_object()).and_then(|hints| hints.get(raw)).cloned();
        let mut pins = files.to_vec();
        pins.extend(files.iter().filter_map(|raw| hint_of(raw)?.get("path")?.as_str().map(str::to_string)));
        let wanted = &caller.wanted;
        let _pins = self.reserve(&pins, &BTreeMap::new(), "start", wanted)?;
        let planned = self.planned_files(files, &hint_of)?;
        let own = std::sync::Arc::new(self.own_copies(files, hints, use_cache, wanted));
        own.tell(caller)?;
        // The whole, and each file's place in it, known before the first byte: of a whole copy here what the start reads in the end, a size the controller hinted, else one on this disk, else one it says.
        let mut sizes: Vec<u64> = Vec::with_capacity(planned.len());
        for raw in &planned {
            sizes.push(own.bytes_of(raw).unwrap_or_else(|| self.plan_size(raw, hint_of(raw).as_ref(), wanted)));
        }
        let weights: BTreeMap<String, u64> = planned.iter().cloned().zip(sizes.iter().copied()).collect();
        let whole =
            sizes.iter().try_fold(0u64, |sum, n| sum.checked_add(*n)).ok_or_else(|| AppError::new("model sizes overflow"))?;
        let _plan = self.room_for_start(files, hints, use_cache, &weights, wanted, &own)?;
        let mut before = 0u64;
        let mut places: BTreeMap<String, Whole> = BTreeMap::new();
        for (raw, size) in planned.iter().zip(sizes.iter()) {
            places.insert(raw.clone(), (before, whole));
            before += size;
        }
        let plan = std::sync::Arc::new(places);
        wanted.check()?;
        (self.report)(&caller.cell, Self::whole_report(0, whole));
        // Fetch as the start asks: each named file (its `ensure` brings every part of a split one). The plan rides along so each file's copy says its place in the WHOLE volume, not its own bytes alone (issue #262).
        let count = files.len();
        let mut results = Vec::with_capacity(count);
        for (at, raw) in files.iter().enumerate() {
            let short = Path::new(raw).file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let label = if count > 1 { format!("{short} ({}/{count})", at + 1) } else { short };
            let fetch = Fetch {
                report: true,
                label,
                use_cache,
                cell: caller.cell.clone(),
                hint: hint_of(raw),
                plan: Some(std::sync::Arc::clone(&plan)),
                whole: None,
                wanted: wanted.clone(),
                told: caller.told.clone(),
                own: Some(std::sync::Arc::clone(&own)),
            };
            results.push(self.ensure(raw, &fetch)?.display().to_string());
        }
        wanted.check()?;
        (self.report)(&caller.cell, Self::whole_report(whole, whole));
        Ok(results)
    }

    /// The whole copy's figures as a progress record: how much of the whole volume is here, over the whole (issue #262).
    fn whole_report(done: u64, whole: u64) -> Map<String, Value> {
        let mut words = Map::new();
        words.insert("downloadedBytes".to_string(), json!(done));
        words.insert("totalBytes".to_string(), json!(whole));
        words
    }

    /// How many bytes one file of a start's plan weighs, before it is copied: the controller's hint, else the copy or in-place file already on this disk,
    /// else the length the controller says for it. A size nobody says is 0: it adds nothing to the whole rather than a guess.
    pub(super) fn plan_size(&self, raw: &str, hint: Option<&Value>, wanted: &Wanted) -> u64 {
        // absent-ok: a size nobody said.
        self.size_of_one(raw, hint, Self::DOWNLOAD_TIMEOUT, wanted).unwrap_or(0)
    }

    /// The same for a look for room. It tells a controller that does not answer, no word on the file, from one that says the library has none.
    pub(super) fn look_size(&self, raw: &str, hint: Option<&Value>, wanted: &Wanted) -> Result<u64, NoRoom> {
        match self.size_of_one(raw, hint, Self::LOOK_TIMEOUT, wanted)? {
            0 => Err(Self::no_size(raw).said(GroupCopies::NOT_IN_LIBRARY, [("file", raw)]).into()),
            size => Ok(size),
        }
    }

    /// The refusal of a file nobody knows the size of.
    pub(super) fn no_size(raw: &str) -> AppError {
        AppError::with_status(format!("model download failed: size unknown for {raw}"), 409)
    }

    fn size_of_one(&self, raw: &str, hint: Option<&Value>, silence: Duration, wanted: &Wanted) -> Result<u64, NoRoom> {
        let hinted = hint.and_then(|hint| hint.get("size")).and_then(Value::as_u64).filter(|size| *size != 0);
        let on_disk = |path: PathBuf| fs::metadata(path).ok().filter(fs::Metadata::is_file).map(|meta| meta.len());
        let here = || on_disk(self.cache_dir().join(raw)).or_else(|| on_disk(Self::in_place(raw, hint)?));
        hinted.or_else(here).map_or_else(|| self.said_size(raw, silence, wanted), Ok)
    }

    /// The length the controller says for `raw`, asked with a range of one byte so no body is copied: `Content-Range: bytes 0-0/<whole>`. A controller that
    /// answers the whole file instead says its length in `Content-Length`. 0 when it says none.
    fn said_size(&self, raw: &str, silence: Duration, wanted: &Wanted) -> Result<u64, NoRoom> {
        let url = format!("{}/api/models/download?path={}", self.controller(raw)?, Percent::encode_path(raw));
        let mut fields = self.token_fields();
        fields.push(("Range", "bytes=0-0".to_string()));
        let answer = match self.http.get_in_turns(&url, &fields, Wanted::turns(silence, wanted.go_on())) {
            Ok(answer) => answer,
            Err(HttpError::Status(404, _)) => return Ok(0),
            Err(error) => return Err(NoRoom::unsaid(format!("the controller does not say how long {raw} is: {error}"))),
        };
        let said = |field: &str| answer.head.headers.get(field);
        let whole = said("Content-Range").map(|range| range.rsplit('/').next().map(str::to_string));
        // absent-ok: a head that names no length says none; 0 adds nothing to the plan rather than a guess.
        Ok(whole.unwrap_or_else(|| said("Content-Length")).and_then(|whole| whole.trim().parse().ok()).unwrap_or(0))
    }

    /// One file from the controller into `local`, through `temporary`. `record`: written down as this scout's download: a folder's files are not, the folder is.
    pub(super) fn download(
        &self,
        raw: &str,
        local: &Path,
        temporary: &Path,
        label: &str,
        writer: &Writer<'_>,
        record: bool,
    ) -> Result<PathBuf, AppError> {
        self.flying(temporary, true);
        let done = self
            .brought(raw, local, temporary, label, writer, record)
            .and_then(|source| self.named(local, temporary, source, record));
        self.flying(temporary, false);
        done.map(|()| local.to_path_buf())
    }

    /// Its bytes into `temporary`, and the mark the library knows it by. Transient errors, a controller restarting during a deploy, are tried again with a rest
    /// between, for as long as anybody needs the file.
    pub(super) fn brought(
        &self,
        raw: &str,
        local: &Path,
        temporary: &Path,
        label: &str,
        writer: &Writer<'_>,
        record: bool,
    ) -> Result<Option<String>, AppError> {
        let url = &format!("{}/api/models/download?path={}", self.controller(raw)?, Percent::encode_path(raw));
        let tries = RetryDelays::ALL.len() + 1;
        let mut last = String::from("no attempts made");
        // What the file weighs, from the first answer: only this start's tries go on from what they left. A temporary file found from before may be of another file under the same name.
        let mut whole = 0;
        for attempt in 0..tries {
            if record {
                self.downloaded.add(temporary);
            }
            match self.copied(url, local, temporary, label, writer, &mut whole) {
                Ok((done, source)) => {
                    Log::line(&format!("[llama-node] download complete: {label} — {done} bytes"));
                    return Ok(source);
                }
                Err(words) => last = words,
            }
            if !writer.goes_on() {
                break;
            }
            Log::line(&format!("[llama-node] download error (attempt {}/{tries}): {label} — {last}", attempt + 1));
            let low = last.to_lowercase();
            let transient = Self::TRANSIENT.iter().any(|word| low.contains(word));
            let Some(rest) = RetryDelays::ALL.get(attempt).filter(|_| transient) else { break };
            self.say_the_next_try(label, attempt, &last, rest.as_secs(), writer);
            if !writer.rests(*rest) {
                break;
            }
        }
        // What cannot be removed was never written.
        drop(fs::remove_file(temporary));
        if record {
            self.downloaded.forget(temporary);
        }
        // The folders the start made for it, when nothing else lies in them: a copy refused before its first byte left three empty ones (2026-11-03).
        Self::parents_left_empty(temporary, &self.cache_dir());
        if !writer.goes_on() {
            Log::line(&format!(
                "[llama-node] {label}: its copy ended half way — its start was stopped, and nobody else needs the file"
            ));
            return Err(Wanted::stopped());
        }
        Err(AppError::with_status(format!("model download failed: {last}"), 500))
    }

    /// Gives the file that came into `temporary` its name; `source`: the mark the library knows it by.
    pub(super) fn named(&self, local: &Path, temporary: &Path, source: Option<String>, record: bool) -> Result<(), AppError> {
        fs::rename(temporary, local).map_err(|error| AppError::with_status(format!("model download failed: {error}"), 500))?;
        if record {
            self.downloaded.add(local);
            self.remember_source(local, source.zip(Self::identity(local)));
            self.downloaded.forget(temporary);
        }
        Ok(())
    }

    fn say_the_next_try(&self, label: &str, attempt: usize, why: &str, rest: u64, writer: &Writer<'_>) {
        Log::line(&format!("[llama-node] download transient error (attempt {}): {why} — retrying in {rest}s…", attempt + 1));
        writer.progress(json!({"downloadingFile": format!("{label} (retry {} in {rest}s…)", attempt + 1)}));
    }

    /// The answer to one try, and how much of the file is here already: a try goes on from what the last one left, so that a controller restarted at 90 GB of a model does not send them again (2026-11-03).
    /// A controller that gives no parts, or a file that changed meanwhile, starts over.
    fn asked_from<'a>(
        &self,
        url: &str,
        temporary: &Path,
        whole: &mut u64,
        go_on: &'a dyn Fn() -> bool,
    ) -> Result<(HttpAnswer<InTurns<'a>>, u64), String> {
        // absent-ok: what is not there has nothing to go on from.
        let have = if *whole == 0 { 0 } else { fs::metadata(temporary).map_or(0, |meta| meta.len()) };
        let mut fields = self.token_fields();
        if have != 0 {
            fields.push(("Range", format!("bytes={have}-")));
        }
        let answer = match self.http.get_in_turns(url, &fields, Wanted::turns(Self::DOWNLOAD_TIMEOUT, go_on)) {
            Ok(answer) => answer,
            // Less there than here: another file now, and all of it is asked for again.
            Err(HttpError::Status(416, _)) if have != 0 => {
                *whole = 0;
                return Err("incomplete download: the file at the controller changed during its copy".to_string());
            }
            Err(error) => return Err(error.to_string()),
        };
        if answer.head.status != 206 {
            return Ok((answer, 0));
        }
        // absent-ok: a part that does not say which it is is taken for no part of this file.
        let said = answer.head.headers.get("Content-Range").unwrap_or_default();
        if have == 0 || !said.starts_with(&format!("bytes {have}-")) || !said.ends_with(&format!("/{whole}")) {
            *whole = 0;
            return Err("incomplete download: the file at the controller changed during its copy".to_string());
        }
        Ok((answer, have))
    }

    /// The unfinished file: made anew, or written on from the `have` bytes of it that came.
    fn opened(temporary: &Path, have: u64) -> Result<fs::File, String> {
        let opened = if have == 0 { fs::File::create(temporary) } else { fs::OpenOptions::new().append(true).open(temporary) };
        opened.map_err(|error| error.to_string())
    }

    /// One try: the bytes read, or why not. A connection closed before all its bytes came is no copy: that is how a network's blip or a restart looks.
    fn copied(
        &self,
        url: &str,
        local: &Path,
        temporary: &Path,
        label: &str,
        writer: &Writer<'_>,
        whole: &mut u64,
    ) -> Result<(u64, Option<String>), String> {
        let go_on = || writer.goes_on();
        let (answer, have) = self.asked_from(url, temporary, whole, &go_on)?;
        let coming: u64 =
            answer.head.headers.get("Content-Length").and_then(|said| said.trim().parse().ok()).ok_or("download size unknown")?;
        let total = if have == 0 { coming } else { *whole };
        *whole = total;
        self.download_sizes.remember(&self.cache_dir(), temporary, total);
        let source = answer.head.headers.get("X-Caravan-Source").filter(|_| have == 0);
        self.before_write(local, coming, label, &|| writer.is_needed())?;
        let mut file = Self::opened(temporary, have)?;
        let mut body = answer.body;
        let mut pace = CopyPace::default();
        let mut pages = WrittenPages::new(label);
        writer.progress(json!({"phase": "downloading", "downloadedBytes": have, "totalBytes": total, "downloadingFile": label, "downloadBytesPerSec": null}));
        pace.add(have as i64, self.clock.monotonic());
        let (mut done, mut last_report) = (have, have);
        let mut chunk = vec![0u8; Self::CHUNK];
        loop {
            let count = match body.read(&mut chunk) {
                Ok(count) => count,
                // An answer that ends before the length it said is told from a whole one by the count below: its words are what a retry goes by.
                Err(error) if total != 0 && error.kind() == std::io::ErrorKind::UnexpectedEof => 0,
                Err(error) => return Err(error.to_string()),
            };
            if count == 0 {
                pages.drop_to(&file, done);
                break;
            }
            if done.saturating_add(count as u64) > total {
                return Err("download exceeds the announced size".into());
            }
            self.check_free(temporary, total.saturating_sub(done))?;
            file.write_all(chunk.get(..count).unwrap_or_default()).map_err(|error| error.to_string())?;
            done += count as u64;
            self.remaining(local, total.saturating_sub(done));
            pages.wrote(&file, done);
            pace.add(done as i64, self.clock.monotonic());
            if done - last_report >= Self::PROGRESS_STEP as u64 {
                last_report = done;
                writer.progress(json!({"downloadedBytes": done, "downloadBytesPerSec": pace.rate()}));
            }
        }
        writer.progress(json!({"downloadedBytes": done, "downloadBytesPerSec": pace.rate()}));
        if total != 0 && done != total {
            return Err(format!(
                "incomplete download: received {done} of {total} bytes ({:.1}%) — connection closed prematurely",
                done as f64 / total as f64 * 100.0
            ));
        }
        Ok((done, source))
    }
}
