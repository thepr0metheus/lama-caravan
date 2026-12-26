//! A model that is a folder: a checkpoint, a whisper cache, a robot policy, rebuilt in the cache through the controller. `ensure_folder` and its parts of `ModelFetcher`.

use crate::errors::AppError;
use crate::http_client::{HttpAnswer, HttpError};
use crate::log::Log;
use crate::models::beside::Coming;
use crate::models::fetch::Fetch;
use crate::models::fetcher::ModelFetcher;
use crate::models::files::{OneSpaceJson, Resolved};
use crate::models::last_copy::Round;
use crate::models::pair::{Asked, Given};
use crate::models::reservations::{NoRoom, Plan};
use crate::models::shared::CopyTurn;
use crate::models::wanted::Wanted;
use rules::{Coerce, GroupCopies};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use wire::Percent;

/// What the listing of a model folder here says of it, written into it as it came.
#[derive(Debug)]
pub(super) enum Built {
    /// All it names lies there.
    Whole(Value),
    /// Something it names does not: a copy or a deletion was broken off there, and no engine has a model in it.
    Broken,
    /// There is none, or none that reads: what lies there is known by itself alone.
    Unlisted,
}

/// A model folder on its way here: its files are written into `part`, which takes the name `local` once all of them came. A folder that is completed where it lies is its own `part`.
pub(super) struct FolderCopy<'a> {
    models: &'a ModelFetcher,
    raw: &'a str,
    local: PathBuf,
    part: PathBuf,
    listing: &'a Value,
    /// Its room, for as long as it comes.
    _room: Arc<Plan>,
}

impl<'a> FolderCopy<'a> {
    pub(super) fn begun(
        models: &'a ModelFetcher,
        raw: &'a str,
        local: &Path,
        part: PathBuf,
        listing: &'a Value,
        wanted: &Wanted,
    ) -> Result<Self, AppError> {
        let room = models.reserve(&[raw.to_string()], &models.folder_writes(&part, listing)?, raw, wanted)?;
        fs::create_dir_all(&part).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        // Marked before it is on the record: an unfinished folder there that nobody writes goes when room is needed (`Goes::Halfway`).
        models.flying(&part, true);
        models.downloaded.add(&part);
        Ok(Self { models, raw, local: local.to_path_buf(), part, listing, _room: room })
    }

    fn listed(&self, field: &str) -> &'a [Value] {
        // absent-ok: a listing without the field was refused where it came (`is_listing`).
        self.listing.get(field).and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }

    /// Each file it does not hold yet, then the links and the mark. One that nobody needs any more ends at the file it is at (`Writer`), and what came
    /// whole stays: whoever needs the folder goes on from there.
    pub(super) fn brought(&self, turn: &CopyTurn<'_>, fetch: &Fetch) -> Result<(), AppError> {
        let (raw, part, files) = (self.raw, &self.part, self.listed("files"));
        let raw_name = ModelFetcher::name_of(Path::new(raw));
        for (at, item) in files.iter().enumerate() {
            let rel = Coerce::text(item.get("path"));
            let target = ModelFetcher::inside(part, &rel)?;
            let size = item.get("size").and_then(Value::as_u64);
            if target.metadata().is_ok_and(|meta| meta.is_file() && Some(meta.len()) == size) {
                continue;
            }
            ModelFetcher::made_parent(&target)?;
            let label = format!("{raw_name}/{rel} ({}/{})", at + 1, files.len());
            let writer = turn.writer(self.models, &self.local, &fetch.wanted);
            let name = format!("{raw}/{rel}");
            // What lies in a folder that is completed where it is may be the last of its model.
            if self.part == self.local && ModelFetcher::holds_a_model(&target) {
                let hint = Some(json!({"size": size}));
                self.models.brought_over(Coming { raw: &name, label, writer }, &Fetch { hint, ..fetch.clone() })?;
                continue;
            }
            let temporary = target.with_file_name(format!("{}.tmp", ModelFetcher::name_of(&target)));
            self.models.download(&name, &target, &temporary, &label, &writer, false)?;
        }
        for item in self.listed("links") {
            self.models.made_link(raw, part, item, fetch)?;
        }
        let mark = OneSpaceJson::text(self.listing).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        let at = part.join(ModelFetcher::FOLDER_MARK);
        fs::write(&at, mark).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        self.models.remaining(&at, 0);
        Ok(())
    }

    /// Gives it its name, in place of the folder this scout had there.
    pub(super) fn named(&self) -> Result<(), AppError> {
        let (local, record) = (&self.local, &self.models.downloaded);
        if self.part != *local {
            self.models.takes_its_name(&self.part, local)?;
        }
        // What is on its listing is the folder's from now on. Any other file that came by itself is on the record by itself still.
        let listed: BTreeSet<PathBuf> =
            self.listed("files").iter().map(|file| local.join(Coerce::text(file.get("path")))).collect();
        record.forget_under(local, |path| listed.contains(path));
        self.models.remember_source(local, None);
        let (files, links) = (self.listed("files").len(), self.listed("links").len());
        let bytes = Coerce::text(self.listing.get("size"));
        Log::line(&format!("[llama-node] folder complete: {} — {files} files, {links} links, {bytes} bytes", self.raw));
        Ok(())
    }

    /// Takes away what came, which is not to be a model.
    pub(super) fn taken_away(&self) {
        // What cannot be removed goes when room is needed, as any unfinished folder does.
        if fs::remove_dir_all(&self.part).is_ok() {
            self.models.downloaded.forget(&self.part);
        }
    }
}

impl Drop for FolderCopy<'_> {
    fn drop(&mut self) {
        self.models.flying(&self.part, false);
    }
}

impl ModelFetcher {
    /// Written last into a folder this scout rebuilt: its listing, so that a folder without it is one whose fetch did not finish. The keeper names such a
    /// folder among the copies this machine holds (issue #170), so the crate reads the mark too.
    pub(crate) const FOLDER_MARK: &'static str = ".caravan-folder.json";

    /// Its listing, then each file through the download a file takes, then each link inside it. The files land in `<folder>.part`, and the folder takes its name only when everything is in place: a fetch
    /// cut short is resumed, and never read as a model. A folder that lies here and is not whole is completed where it is, and nothing of it is deleted. One this scout did not download is not written into.
    pub fn ensure_folder(&self, raw: &str, fetch: &Fetch) -> Result<PathBuf, AppError> {
        let lock = self.copy_lock(raw);
        let turn = lock.join(fetch)?;
        let local = self.cache_dir().join(raw);
        let one_here = fetch.use_cache || turn.one_came();
        if one_here && self.is_here_as_listed(raw, &local, &fetch.wanted) {
            return Ok(local);
        }
        // Whose the folder there is, is asked before a byte is fetched.
        let part = self.written_into(&local)?;
        let listing = self.folder_listing(raw, &fetch.wanted)?;
        let folder = FolderCopy::begun(self, raw, &local, part, &listing, &fetch.wanted)?;
        folder.brought(&turn, fetch)?;
        folder.named()?;
        turn.came_whole();
        Ok(folder.local.clone())
    }

    /// Where the files of the folder `local` are written: into it, when it is there and all of it is this scout's, on the record as a folder or file by file, and beside it else.
    fn written_into(&self, local: &Path) -> Result<PathBuf, AppError> {
        let Some(there) = Self::folder_place(local)? else { return Ok(Self::part_of(local)) };
        if self.downloaded.has(local) || (there.is_dir() && self.downloaded.foreign_in(local).is_empty()) {
            return Ok(if there.is_dir() { local.to_path_buf() } else { Self::part_of(local) });
        }
        Err(Self::not_ours(local))
    }

    fn saved_listing(local: &Path) -> Option<Value> {
        let text = fs::read(local.join(Self::FOLDER_MARK)).ok()?;
        serde_json::from_slice(&text).ok().filter(Self::is_listing)
    }

    fn downloaded_folder<'path>(&self, file: &'path Path, root: &Path) -> Option<&'path Path> {
        file.parent()?.ancestors().take_while(|dir| *dir != root).find(|dir| self.downloaded.has(dir))
    }

    /// A folder need not be whole for one model in it to be whole. Every part must match the listing the scout saved at download.
    pub(super) fn holding_folder(&self, parts: &[String]) -> Option<PathBuf> {
        let root = self.cache_dir();
        let first = root.join(parts.first()?);
        let folder = self.downloaded_folder(&first, &root)?;
        let listing = Self::saved_listing(folder)?;
        let holds = |part: &String| Self::whole_member(folder, &listing, &root.join(part));
        parts.iter().all(holds).then(|| folder.to_path_buf())
    }

    /// A later part may have no size hint. Only a known size mismatch rules out a cache hit. An interrupted
    /// folder download may have no listing yet, and a separate download can be newer than the listing.
    pub(super) fn fits_folder(&self, file: &Path) -> bool {
        let Some(folder) = self.downloaded_folder(file, &self.cache_dir()) else { return true };
        if self.downloaded.has(file) {
            return true;
        }
        let Some(listing) = Self::saved_listing(folder) else { return true };
        let size = listing.get("files").and_then(Value::as_array).and_then(|files| {
            files.iter().find_map(|item| {
                let name = item.get("path")?.as_str()?;
                if folder.join(name) != file {
                    return None;
                }
                item.get("size")?.as_f64()
            })
        });
        !size.is_some_and(|bytes| file.metadata().is_ok_and(|meta| meta.len() as f64 != bytes))
    }

    fn whole_member(folder: &Path, listing: &Value, file: &Path) -> bool {
        let Some(files) = listing.get("files").and_then(Value::as_array) else { return false };
        files.iter().any(|item| {
            let Some(name) = item.get("path").and_then(Value::as_str) else { return false };
            let size = item.get("size").and_then(Value::as_u64);
            folder.join(name) == file
                && Self::inside(folder, name).is_ok()
                && file.metadata().is_ok_and(|meta| meta.is_file() && meta.len() != 0 && Some(meta.len()) == size)
        })
    }

    /// What the listing in the folder at `local` says of it.
    pub(super) fn built_by(local: &Path) -> Built {
        let Some(listing) = Self::saved_listing(local) else { return Built::Unlisted };
        let mut names = ["files", "links"].iter().filter_map(|field| listing.get(field)?.as_array()).flatten();
        // By its name alone: a file a person wrote into is there.
        let lies =
            |item: &Value| Self::inside(local, &Coerce::text(item.get("path"))).is_ok_and(|path| path.symlink_metadata().is_ok());
        if names.all(lies) { Built::Whole(listing) } else { Built::Broken }
    }

    /// Whether two listings are of the same files and links.
    pub(super) fn lists_the_same(one: &Value, other: &Value) -> bool {
        ["files", "links"].iter().all(|field| one.get(field) == other.get(field))
    }

    /// Whether the folder lies here whole, and is what the controller lists now: its listing was written into it when it was built. A controller that does not answer has nothing to say against a whole
    /// copy: a machine that starts its cells at boot may come up first.
    fn is_here_as_listed(&self, raw: &str, local: &Path, wanted: &Wanted) -> bool {
        let Built::Whole(built) = Self::built_by(local) else { return false };
        let Ok(now) = self.folder_listing(raw, wanted) else {
            return true;
        };
        let same = Self::lists_the_same(&built, &now);
        if !same {
            Log::line(&format!("[llama-node] {raw}: the folder here is not what the controller lists — bringing it again"));
        }
        same
    }

    /// A path's last name: the short name a log line and a refusal call its file by.
    pub(super) fn name_of(path: &Path) -> String {
        path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }

    pub(super) fn not_ours(local: &Path) -> AppError {
        let at = local.display().to_string();
        AppError::with_status(format!("{at} is there and was not downloaded by this scout: not replaced"), 409)
            .said(GroupCopies::NOT_OURS, [("file", at)])
    }

    fn made_parent(path: &Path) -> Result<(), AppError> {
        match path.parent() {
            Some(parent) => fs::create_dir_all(parent).map_err(|error| AppError::with_status(error.to_string(), 500)),
            None => Ok(()),
        }
    }

    fn made_link(&self, raw: &str, part: &Path, item: &Value, fetch: &Fetch) -> Result<(), AppError> {
        let rel = Coerce::text(item.get("path"));
        let at = Self::inside(part, &rel)?;
        let target = Coerce::text(item.get("target"));
        if Path::new(&target).is_absolute() {
            return Err(AppError::with_status(
                format!("the controller listed a link out of the folder {raw}: {rel} -> {target}"),
                502,
            ));
        }
        let beside = Path::new(&rel).parent().unwrap_or(Path::new("")).join(&target);
        Self::inside(part, &beside.to_string_lossy())?;
        Self::made_parent(&at)?;
        if let Ok(meta) = at.symlink_metadata() {
            if meta.is_file() && meta.len() != 0 {
                let name = format!("{raw}/{rel}");
                let named = self.cache_dir().join(&name);
                let round = Round::new(self, Self::START_ASKS, fetch.wanted.go_on());
                if let Err(why) = round.replacement(&Asked { named: &named, lies: &at, bytes: meta.len() }) {
                    fetch.wanted.check()?;
                    fetch.told.hears(&self.one_copy_words(&name, None, why, &round));
                    return Ok(());
                }
            }
            fs::remove_file(&at).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        }
        std::os::unix::fs::symlink(&target, &at).map_err(|error| AppError::with_status(error.to_string(), 500))
    }

    /// The controller's answer to the question for a model folder's listing.
    fn listing_answer(&self, raw: &str, go_on: &dyn Fn() -> bool) -> Result<Result<Value, HttpError>, AppError> {
        const TIMEOUT: Duration = Duration::from_secs(60);
        let url = format!("{}/api/models/folder?path={}", self.controller(raw)?, Percent::encode_path(raw));
        Ok(self.http.get_in_turns(&url, &self.token_fields(), Wanted::turns(TIMEOUT, go_on)).and_then(HttpAnswer::json))
    }

    /// The library's listing of the model folder this cache keeps at `path`, or what came in place of one. A folder it hands to no machine is one it cannot give
    /// again.
    pub(super) fn folder_there(&self, path: &Path, go_on: &dyn Fn() -> bool) -> Result<Value, Given> {
        let raw = path.strip_prefix(self.cache_dir()).ok().and_then(Path::to_str).ok_or(Given::NoWord)?;
        match self.listing_answer(raw, go_on).map_err(|_| Given::NoWord)? {
            Ok(listing) => Some(listing).filter(Self::is_listing).ok_or(Given::NoWord),
            Err(HttpError::Status(403 | 409 | 413, _)) => Err(Given::Nothing),
            Err(error) => Err(Given::failed(&error)),
        }
    }

    fn is_listing(said: &Value) -> bool {
        ["files", "links"].iter().all(|field| said.get(field).is_some_and(Value::is_array))
    }

    /// The controller's listing of a model folder: `{files, links, size}`. Where it has no such folder, or hands it to no machine, it will say so again;
    /// whatever else comes in place of a listing is no word on the folder.
    pub(super) fn folder_listing(&self, raw: &str, wanted: &Wanted) -> Result<Value, NoRoom> {
        let listing = self.listing_answer(raw, wanted.go_on())?.map_err(|error| {
            let (why, key) = match error {
                HttpError::Status(404, _) => ("HTTP 404".to_string(), Some(GroupCopies::NOT_IN_LIBRARY)),
                HttpError::Status(status, _) => {
                    (format!("HTTP {status}"), matches!(status, 403 | 409 | 413).then_some(GroupCopies::NOT_LISTED))
                }
                other => (other.to_string(), None),
            };
            let refused = NoRoom::unsaid(format!("the controller does not list the model folder {raw}: {why}"));
            match key {
                Some(key) => refused.refusal.said(key, [("file", raw)]).into(),
                None => refused,
            }
        })?;
        if !Self::is_listing(&listing) {
            return Err(NoRoom::unsaid(format!("the controller's listing of {raw} is not a folder listing")));
        }
        Ok(listing)
    }

    /// `root/rel`, refused when `rel` leaves `root`: the listing comes over the network, and a path like `../../.ssh/authorized_keys` is written nowhere.
    pub fn inside(root: &Path, rel: &str) -> Result<PathBuf, AppError> {
        let refused =
            || AppError::with_status(format!("the controller listed a path that is not inside the folder: {rel:?}"), 502);
        if rel.is_empty() || Path::new(rel).is_absolute() {
            return Err(refused());
        }
        if !Resolved::of(&root.join(rel)).starts_with(Resolved::of(root)) {
            return Err(refused());
        }
        Ok(root.join(rel))
    }
}

impl ModelFetcher {
    /// Charge only missing members, under the same names that the writer will use.
    pub(super) fn folder_writes(&self, part: &Path, listing: &Value) -> Result<BTreeMap<String, u64>, AppError> {
        let mut writes = BTreeMap::new();
        for item in listing.get("files").and_then(Value::as_array).into_iter().flatten() {
            let target = Self::inside(part, &Coerce::text(item.get("path")))?;
            let size = item.get("size").and_then(Value::as_u64).ok_or_else(|| AppError::new("folder member size unknown"))?;
            if !target.metadata().is_ok_and(|meta| meta.is_file() && meta.len() == size) {
                writes.insert(target.display().to_string(), size);
            }
        }
        let mark = OneSpaceJson::text(listing).map_err(|error| AppError::with_status(error.to_string(), 500))?;
        writes.insert(part.join(Self::FOLDER_MARK).display().to_string(), mark.len() as u64);
        Ok(writes)
    }

    pub(super) fn plan_folder(
        &self,
        raw: &str,
        use_cache: bool,
        wanted: &Wanted,
    ) -> Result<std::collections::BTreeMap<String, u64>, NoRoom> {
        let local = self.cache_dir().join(raw);
        if use_cache && self.is_here_as_listed(raw, &local, wanted) {
            return Ok(Default::default());
        }
        let part = self.written_into(&local)?;
        Ok(self.folder_writes(&part, &self.folder_listing(raw, wanted)?)?)
    }
}
