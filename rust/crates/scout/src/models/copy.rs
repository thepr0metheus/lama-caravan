//! One file from the controller to this disk: its tries, its progress, the pages it leaves. The copying part of `ModelFetcher`.

use crate::errors::AppError;
use crate::http_client::{HttpAnswer, HttpError};
use crate::log::Log;
use crate::models::fetcher::{Fetch, ModelFetcher, RoomMaker, Whole};
use crate::models::pace::{CopyPace, RetryDelays, WrittenPages};
use crate::models::shared::SharedCopy;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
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
    const DOWNLOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3600);

    /// What the machine still needs to write once a copy is in: its logs, a cell's own files. Bytes.
    pub(super) const LEFT_FREE: u64 = 20 << 30;
    const GIB: f64 = (1u64 << 30) as f64;

    /// Who makes room when a copy would not fit: told once, for the keeper stands after the fetcher it keeps.
    pub fn room_comes_from(&self, maker: RoomMaker) {
        // A second maker has nothing to add: the first stays.
        drop(self.room_maker.set(maker));
    }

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

    /// What this shelf's disk has free, as the shelf's disks say it (`ShelfParts::disks`); `None` when it does not say.
    pub(super) fn disk_free(&self) -> Option<u64> {
        self.disks.under(&self.cache_dir()).map(|space| space.free)
    }

    /// Admission for a new write. A cache hit requires no free-space reading.
    pub(crate) fn room_for(
        &self,
        total: u64,
        label: &str,
        protected: &std::collections::BTreeSet<PathBuf>,
        until: f64,
    ) -> Result<(), String> {
        if total == 0 {
            return Ok(());
        }
        // The keeper is handed this shelf's reading of its disk, so that the keeper's own test hands it a figure instead.
        let free = || self.disk_free();
        if let Some(make) = self.room_maker.get() {
            return make(total, label, &free, protected, until);
        }
        // No keeper stands yet: the disk alone answers.
        let available = free().ok_or("model disk free space unknown")?;
        let missing = Self::missing(total, available);
        if missing == 0 { Ok(()) } else { Err(self.no_room_words(label, total, available, missing)) }
    }

    pub(super) fn missing(bytes: u64, free: u64) -> u128 {
        (u128::from(bytes) + u128::from(Self::LEFT_FREE)).saturating_sub(u128::from(free))
    }

    pub(super) fn no_room_words(&self, label: &str, total: u64, free: u64, missing: u128) -> String {
        format!(
            "no room for {label}: it takes {:.1} GiB and {} has {:.1} GiB free, reserve {} GiB, missing {missing} bytes ({:.1} GiB). Nothing was copied. {}",
            total as f64 / Self::GIB,
            self.cache_dir().display(),
            free as f64 / Self::GIB,
            Self::LEFT_FREE >> 30,
            missing as f64 / Self::GIB,
            self.shelf.when_full
        )
    }

    /// Fetches a model and its optional projector and draft together.
    pub fn download_all(
        &self,
        model: &str,
        projector: &str,
        draft: &str,
        use_cache: bool,
        cell: &str,
        hints: Option<&Value>,
    ) -> Result<(String, String, String), AppError> {
        let asked: Vec<String> =
            [model, projector, draft].into_iter().filter(|raw| !raw.is_empty()).map(str::to_string).collect();
        let mut rest = self.fetch_all(&asked, use_cache, cell, hints)?.into_iter();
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
    /// is asked for the room of that whole before its first byte (`room_for_start`, issue #502).
    pub fn fetch_all(
        &self,
        files: &[String],
        use_cache: bool,
        cell: &str,
        hints: Option<&Value>,
    ) -> Result<Vec<String>, AppError> {
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let hint_of = |raw: &str| hints.filter(|hints| hints.is_object()).and_then(|hints| hints.get(raw)).cloned();
        let mut pins = files.to_vec();
        pins.extend(files.iter().filter_map(|raw| hint_of(raw)?.get("path")?.as_str().map(str::to_string)));
        let _pins = self.reserve(&pins, &BTreeMap::new(), "start", true)?;
        let planned = self.planned_files(files, &hint_of)?;
        // The whole, and each file's place in it, known before the first byte: a size the controller hinted, else one on this disk, else one the controller says.
        let mut sizes: Vec<u64> = Vec::with_capacity(planned.len());
        for raw in &planned {
            sizes.push(self.plan_size(raw, hint_of(raw).as_ref()));
        }
        let weights: BTreeMap<String, u64> = planned.iter().cloned().zip(sizes.iter().copied()).collect();
        let whole =
            sizes.iter().try_fold(0u64, |sum, n| sum.checked_add(*n)).ok_or_else(|| AppError::new("model sizes overflow"))?;
        let _plan = self.room_for_start(files, hints, use_cache, &weights)?;
        let mut before = 0u64;
        let mut places: BTreeMap<String, Whole> = BTreeMap::new();
        for (raw, size) in planned.iter().zip(sizes.iter()) {
            places.insert(raw.clone(), (before, whole));
            before += size;
        }
        let plan = std::sync::Arc::new(places);
        (self.report)(cell, Self::whole_report(0, whole));
        // Fetch as the start asks: each named file (its `ensure` brings every part of a split one). The plan rides along so each file's copy
        // says its place in the WHOLE volume, not its own bytes alone (issue #262).
        let count = files.len();
        let mut results = Vec::with_capacity(count);
        for (at, raw) in files.iter().enumerate() {
            let short = Path::new(raw).file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let label = if count > 1 { format!("{short} ({}/{count})", at + 1) } else { short };
            let fetch = Fetch {
                report: true,
                label,
                use_cache,
                cell: cell.to_string(),
                hint: hint_of(raw),
                plan: Some(std::sync::Arc::clone(&plan)),
                whole: None,
            };
            results.push(self.ensure(raw, &fetch)?.display().to_string());
        }
        (self.report)(cell, Self::whole_report(whole, whole));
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
    pub(super) fn plan_size(&self, raw: &str, hint: Option<&Value>) -> u64 {
        // absent-ok: a hint with no size says nothing of this file's weight; 0 leaves the whole to the other sources rather than a guess.
        let said = hint.filter(|hint| hint.is_object()).and_then(|hint| hint.get("size")).and_then(Value::as_u64).unwrap_or(0);
        if said != 0 {
            return said;
        }
        let here = self.cache_dir().join(raw);
        if let Ok(meta) = fs::metadata(&here)
            && meta.is_file()
        {
            return meta.len();
        }
        if let Some(place) = Self::in_place(raw, hint)
            && let Ok(meta) = fs::metadata(&place)
            && meta.is_file()
        {
            return meta.len();
        }
        self.said_size(raw)
    }

    /// The length the controller says for `raw`, asked with a range of one byte so no body is copied: `Content-Range: bytes 0-0/<whole>`. A controller that
    /// answers the whole file instead says its length in `Content-Length`. 0 when it says none.
    fn said_size(&self, raw: &str) -> u64 {
        let Ok(controller) = self.controller(raw) else { return 0 };
        let url = format!("{controller}/api/models/download?path={}", Percent::encode_path(raw));
        let mut fields = self.token_fields();
        fields.push(("Range", "bytes=0-0".to_string()));
        let Ok(answer) = self.http.ask("GET", &url, &fields, &[], Self::DOWNLOAD_TIMEOUT) else { return 0 };
        if let Some(said) = answer.head.headers.get("Content-Range") {
            // absent-ok: a range head with no whole after the slash says no length; 0 adds nothing to the plan rather than a guess.
            return said.rsplit('/').next().and_then(|whole| whole.trim().parse().ok()).unwrap_or(0);
        }
        // absent-ok: no Content-Length said is no length; 0 adds nothing to the plan rather than a guess.
        answer.head.headers.get("Content-Length").and_then(|said| said.trim().parse().ok()).unwrap_or(0)
    }

    /// One file from the controller into `local`, through `temporary`. `record`: written down as this scout's download: a folder's files are not, the folder is.
    pub(super) fn download(
        &self,
        raw: &str,
        local: &Path,
        temporary: &Path,
        label: &str,
        copy: &SharedCopy,
        record: bool,
    ) -> Result<PathBuf, AppError> {
        let url = format!("{}/api/models/download?path={}", self.controller(raw)?, Percent::encode_path(raw));
        self.flying(temporary, true);
        let done = self.fetched(&url, local, temporary, label, copy, record);
        self.flying(temporary, false);
        done
    }

    /// Transient errors, a controller restarting during a deploy, are tried again with a rest between.
    fn fetched(
        &self,
        url: &str,
        local: &Path,
        temporary: &Path,
        label: &str,
        copy: &SharedCopy,
        record: bool,
    ) -> Result<PathBuf, AppError> {
        let tries = RetryDelays::ALL.len() + 1;
        let mut last = String::from("no attempts made");
        // What the file weighs, from the first answer: only this start's tries go on from what they left. A temporary file found from before may be of another file under the same name.
        let mut whole = 0;
        for attempt in 0..tries {
            if record {
                self.downloaded.add(temporary);
            }
            match self.copied(url, local, temporary, label, copy, &mut whole) {
                Ok((done, source)) => {
                    Log::line(&format!("[llama-node] download complete: {label} — {done} bytes"));
                    fs::rename(temporary, local)
                        .map_err(|error| AppError::with_status(format!("model download failed: {error}"), 500))?;
                    if record {
                        self.downloaded.add(local);
                        self.remember_source(local, source);
                        self.downloaded.forget(temporary);
                    }
                    return Ok(local.to_path_buf());
                }
                Err(words) => {
                    Log::line(&format!("[llama-node] download error (attempt {}/{tries}): {label} — {words}", attempt + 1));
                    let low = words.to_lowercase();
                    let transient = Self::TRANSIENT.iter().any(|word| low.contains(word));
                    let rest = RetryDelays::ALL.get(attempt).filter(|_| transient);
                    last = words;
                    let Some(rest) = rest else {
                        // What cannot be removed was never written.
                        drop(fs::remove_file(temporary));
                        if record {
                            self.downloaded.forget(temporary);
                        }
                        // The folders the start made for it, when nothing else lies in them: a copy refused before its first byte left three empty ones (2026-11-03).
                        Self::parents_left_empty(temporary, &self.cache_dir());
                        break;
                    };
                    self.say_the_next_try(label, attempt, &last, rest.as_secs(), copy);
                    std::thread::sleep(*rest);
                }
            }
        }
        Err(AppError::with_status(format!("model download failed: {last}"), 500))
    }

    fn say_the_next_try(&self, label: &str, attempt: usize, why: &str, rest: u64, copy: &SharedCopy) {
        Log::line(&format!("[llama-node] download transient error (attempt {}): {why} — retrying in {rest}s…", attempt + 1));
        copy.progress(json!({"downloadingFile": format!("{label} (retry {} in {rest}s…)", attempt + 1)}));
    }

    /// The answer to one try, and how much of the file is here already: a try goes on from what the last one left, so that a controller restarted at 90 GB of a model does not send them again (2026-11-03).
    /// A controller that gives no parts, or a file that changed meanwhile, starts over.
    fn asked_from(&self, url: &str, temporary: &Path, whole: &mut u64) -> Result<(HttpAnswer, u64), String> {
        // absent-ok: what is not there has nothing to go on from.
        let have = if *whole == 0 { 0 } else { fs::metadata(temporary).map_or(0, |meta| meta.len()) };
        let mut fields = self.token_fields();
        if have != 0 {
            fields.push(("Range", format!("bytes={have}-")));
        }
        let answer = match self.http.ask("GET", url, &fields, &[], Self::DOWNLOAD_TIMEOUT) {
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

    /// One try: the bytes read, or why not. A connection closed before all its bytes came is no copy: that is how a network's blip or a restart looks.
    fn copied(
        &self,
        url: &str,
        local: &Path,
        temporary: &Path,
        label: &str,
        copy: &SharedCopy,
        whole: &mut u64,
    ) -> Result<(u64, Option<String>), String> {
        let (answer, have) = self.asked_from(url, temporary, whole)?;
        let coming: u64 =
            answer.head.headers.get("Content-Length").and_then(|said| said.trim().parse().ok()).ok_or("download size unknown")?;
        let total = if have == 0 { coming } else { *whole };
        *whole = total;
        self.download_sizes.remember(&self.cache_dir(), temporary, total);
        let source = answer.head.headers.get("X-Caravan-Source").filter(|_| have == 0);
        self.before_write(local, coming, label)?;
        let opened = if have == 0 { fs::File::create(temporary) } else { fs::OpenOptions::new().append(true).open(temporary) };
        let mut file = opened.map_err(|error| error.to_string())?;
        let mut body = answer.body;
        let mut pace = CopyPace::default();
        let mut pages = WrittenPages::new(label);
        copy.progress(json!({"phase": "downloading", "downloadedBytes": have, "totalBytes": total, "downloadingFile": label, "downloadBytesPerSec": null}));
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
                copy.progress(json!({"downloadedBytes": done, "downloadBytesPerSec": pace.rate()}));
            }
        }
        copy.progress(json!({"downloadedBytes": done, "downloadBytesPerSec": pace.rate()}));
        if total != 0 && done != total {
            return Err(format!(
                "incomplete download: received {done} of {total} bytes ({:.1}%) — connection closed prematurely",
                done as f64 / total as f64 * 100.0
            ));
        }
        Ok((done, source))
    }
}
