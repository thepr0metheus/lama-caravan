//! An install from the caravan's copy of the version (#225, docs/engine-packages.md «Копия на NAS»): the controller hands the copy's pieces
//! with the install, each by its SHA-256, and the scout fetches a piece from the controller (`GET /api/engines/copies/piece?sha256=`)
//! before it asks the piece's author.
//!
//! Copy first, author second: a copy that is never used is never tested, and would be found broken exactly when the author's files are
//! gone. Taken first, it is checked on every install while the author still has the files; when it does not serve — a piece of another
//! sum, a controller that does not answer, a snapshot not at the pinned commit — the author's files do, and the log says why the copy
//! did not. Each piece is held to the same pin as the author's: the pinned SHA-256, the pinned commit.

use super::source::SourceFetch;
use crate::errors::AppError;
use crate::models::files::Resolved;
use crate::runtimes::prism_archive::ArchiveLine;
use rules::{Coerce, PinForms};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use wire::Percent;

/// One piece of the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandedPiece {
    /// What it is: `archive`, `fetch`, `git`, `wheels`.
    pub kind: String,
    /// Its name.
    pub name: String,
    /// Its SHA-256.
    pub sha256: String,
}

/// The copy an install was handed, and where its pieces are fetched from.
#[derive(Debug, Clone)]
pub struct InstallCopy {
    pieces: Vec<HandedPiece>,
    controller: String,
    fields: Vec<(&'static str, String)>,
}

impl InstallCopy {
    /// The kinds of pieces a copy has.
    pub const KINDS: [&'static str; 4] = ["archive", "fetch", "git", "wheels"];

    /// The copy `said` names (`{pieces: [{kind, name, sha256}]}`) at the controller `controller`, asked with `token`; none when the
    /// install names none. A copy that does not read refuses the install (400): the controller wrote it, and a copy taken for none
    /// would be a fallback that silently never happens. A copy with no controller to fetch it from is none, said in the log.
    pub fn read(said: Option<&Value>, controller: &str, token: &str) -> Result<Option<Self>, AppError> {
        let Some(said) = said.filter(|said| !said.is_null()) else {
            return Ok(None);
        };
        let pieces =
            said.get("pieces").and_then(Value::as_array).ok_or_else(|| AppError::new("copy.pieces: a list of pieces"))?;
        let mut out = Vec::new();
        for (at, piece) in pieces.iter().enumerate() {
            let text = |name: &str| Coerce::text(piece.get(name));
            let (kind, name, sha256) = (text("kind"), text("name"), text("sha256"));
            if !Self::KINDS.contains(&kind.as_str()) || name.is_empty() || !PinForms::sha256(&sha256) {
                return Err(AppError::new(format!("copy.pieces[{}]: a piece of a kind, a name and a SHA-256", at + 1)));
            }
            out.push(HandedPiece { kind, name, sha256 });
        }
        let fields = if token.is_empty() { Vec::new() } else { vec![("X-Caravan-Token", token.to_string())] };
        Ok(Some(Self { pieces: out, controller: controller.trim_end_matches('/').to_string(), fields }))
    }

    /// The piece of `kind`, of the SHA-256 `sha256` when it is said: a source's archive and a fetched file are known by their pin.
    pub fn piece(&self, kind: &str, sha256: Option<&str>) -> Option<&HandedPiece> {
        self.pieces.iter().find(|piece| piece.kind == kind && sha256.is_none_or(|sum| piece.sha256 == sum))
    }

    /// Where the controller serves `piece`; none when the scout knows no controller.
    pub fn url(&self, piece: &HandedPiece) -> Option<String> {
        (!self.controller.is_empty())
            .then(|| format!("{}/api/engines/copies/piece?sha256={}", self.controller, Percent::encode(&piece.sha256)))
    }

    /// The fields a request to the controller carries: the fleet token.
    pub fn fields(&self) -> &[(&'static str, String)] {
        &self.fields
    }
}

impl SourceFetch<'_> {
    /// The copy's `piece` fetched into `file`, held to its SHA-256; why not, in words, when it did not serve.
    pub(super) fn take_from_copy(&self, copy: &InstallCopy, piece: &HandedPiece, file: &Path) -> Result<(), String> {
        let url = copy.url(piece).ok_or("this scout knows no controller to fetch it from")?;
        self.out.say(&format!("taking {} from the caravan's copy", piece.name));
        let digest = self.download(&url, copy.fields(), file, "the copy's piece").map_err(|end| end.error)?;
        if digest != piece.sha256 {
            drop(fs::remove_file(file));
            return Err(format!("its SHA-256 is {digest}, the copy's is {}", piece.sha256));
        }
        Ok(())
    }

    /// Says that the copy's `name` did not serve and why, and clears what it left in the folder: the author's files come next.
    pub(super) fn copy_failed(&self, name: &str, why: &str) {
        self.out.say(&format!("the caravan's copy of {name} did not serve: {why}; taking it from its author"));
        self.clear();
    }

    /// Everything of the version's folder but its mark: what a piece of the copy left before it was refused.
    fn clear(&self) {
        let entries = fs::read_dir(self.folder).into_iter().flatten().flatten();
        for entry in entries.filter(|entry| entry.file_name() != super::EngineShelf::MARK) {
            let path = entry.path();
            // What cannot be removed is said by the author's step that meets it.
            drop(if path.is_dir() && !path.is_symlink() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) });
        }
    }

    /// The copy's wheels, unpacked into the folder's `.caravan-wheels` once and found there after: what pip is handed beside the index,
    /// for the venv of a pip source and for the steps (`PIP_FIND_LINKS`). None when the copy has none, or when they did not serve — said.
    pub(super) fn wheels(&self, copy: &InstallCopy) -> Option<PathBuf> {
        let piece = copy.piece("wheels", None)?;
        let folder = self.folder.join(Self::WHEELS);
        if folder.is_dir() {
            return Some(folder);
        }
        let file = self.folder.join(Self::DOWNLOAD);
        let made = self.take_from_copy(copy, piece, &file).and_then(|()| {
            fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
            self.unpack_piece(&file, &folder)
        });
        match made {
            Ok(()) => Some(folder),
            Err(why) => {
                self.out.say(&format!("the caravan's copy of {} did not serve: {why}; pip asks the index alone", piece.name));
                // What the refused piece left goes: nothing reads it.
                drop(fs::remove_dir_all(&folder));
                drop(fs::remove_file(&file));
                None
            }
        }
    }

    /// The tar archive `file`, a piece of the copy, unpacked into `into` only when every member stays inside it.
    pub(super) fn unpack_piece(&self, file: &Path, into: &Path) -> Result<(), String> {
        let name = file.display().to_string();
        let listing = self.commands.run(&["tar", "-tvf", &name], Self::LISTING).ok().filter(crate::commands::Ran::ok);
        let listing = listing.ok_or("tar cannot list it")?;
        let root = Resolved::of(into);
        for line in listing.stdout.lines() {
            ArchiveLine::read(line).check(&root, "engine").map_err(|refused| refused.message)?;
        }
        self.command(&["tar", "-xf", &name, "-C", &root.display().to_string(), "--no-same-owner"]).map_err(|end| end.error)?;
        fs::remove_file(file).map_err(|error| error.to_string())
    }

    /// A repository's snapshot from the copy, unpacked into the folder and held to the pinned commit by git itself: `HEAD` at it, every
    /// object's hash its own (`fsck`), every file as committed and none beside (`status`), each submodule at the commit its superproject
    /// records. Its commit.
    pub(super) fn git_from_copy(&self, copy: &InstallCopy, piece: &HandedPiece, commit: &str) -> Result<String, String> {
        let file = self.folder.join(Self::DOWNLOAD);
        self.take_from_copy(copy, piece, &file)?;
        self.unpack_piece(&file, self.folder)?;
        let asked = |argv: &[&str]| -> Result<String, String> {
            let folder = self.folder.display().to_string();
            let mut full = vec!["git", "-C", folder.as_str(), "-c", "core.fsmonitor=false"];
            full.extend_from_slice(argv);
            let ran = self.commands.run(&full, Self::LISTING).map_err(|missed| missed.words("git"))?;
            if ran.ok() { Ok(ran.stdout) } else { Err(format!("git {} ended badly: {}", argv.join(" "), ran.stderr.trim())) }
        };
        let at = asked(&["rev-parse", "HEAD"])?.trim().to_string();
        if at != commit {
            return Err(format!("the snapshot is at {at}, the package pins {commit}"));
        }
        asked(&["fsck", "--no-progress", "--no-dangling"])?;
        // The installer's mark lies in the folder beside the snapshot: it is the installer's, not the repository's.
        let mark = format!(":(exclude){}", super::EngineShelf::MARK);
        let changed = asked(&["status", "--porcelain", "--untracked-files=all", "--ignore-submodules=none", "--", ".", &mark])?;
        if let Some(first) = changed.lines().next() {
            return Err(format!("the snapshot is not as committed: {first}"));
        }
        let modules = asked(&["submodule", "status", "--recursive"])?;
        if let Some(off) = modules.lines().find(|line| !line.starts_with(' ')) {
            return Err(format!("a submodule is not at its commit: {off}"));
        }
        self.out.say(&format!("the copy's snapshot is at {commit}, the pinned commit, every object and file its own"));
        Ok(at)
    }
}

#[cfg(test)]
mod tests;
