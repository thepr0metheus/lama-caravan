//! A version's source put into its folder, each kind its own way and each held to its pin before anything of it runs: a repository
//! fetched at its tag and checked out only at the pinned commit, an archive unpacked only when its SHA-256 is the pinned one and every
//! member lands inside the folder, packages of exact versions into a venv of the engine's own; then the files beside it (`[[fetch]]`),
//! each kept only at its pinned SHA-256. A piece the caravan's copy holds is taken from it first, its author asked when it does not
//! serve (copy.rs).

use super::copy::InstallCopy;
use crate::commands::Commands;
use crate::http_client::HttpClient;
use crate::models::files::Resolved;
use crate::runtimes::job::{JobEnd, JobOutput};
use crate::runtimes::prism_archive::ArchiveLine;
use net::Sha256;
use rules::{EngineSource, FetchFile};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

/// What a release archive is, by its first bytes: one `tar` unpacks, or why not.
pub struct ArchiveKind;

impl ArchiveKind {
    /// The heads `tar` unpacks: gzip, bzip2, xz, zstd; a plain tar says `ustar` at 257.
    const PACKED: [&'static [u8]; 4] = [b"\x1f\x8b", b"BZh", b"\xfd7zXZ\x00", b"\x28\xb5\x2f\xfd"];
    const ZIP: &'static [u8] = b"PK\x03\x04";
    const TAR_AT: usize = 257;

    /// Whether `head`, the archive's first 512 bytes, is one `tar` unpacks; why not, in words.
    pub fn check(head: &[u8]) -> Result<(), String> {
        if Self::PACKED.iter().any(|magic| head.starts_with(magic))
            || head.get(Self::TAR_AT..).is_some_and(|at| at.starts_with(b"ustar"))
        {
            return Ok(());
        }
        if head.starts_with(Self::ZIP) {
            return Err("a zip archive: the installer unpacks tar archives (gzip, bzip2, xz, zstd or none)".to_string());
        }
        Err("not an archive tar unpacks".to_string())
    }
}

/// One version's source, put into its folder: every line into the job's output, every failure a `JobEnd` in words.
pub struct SourceFetch<'a> {
    /// The job's output.
    pub out: &'a JobOutput<'a>,
    /// The version's folder.
    pub folder: &'a Path,
    /// What every command runs with.
    pub environment: &'a BTreeMap<String, String>,
    /// The questions to the machine's tools: the commit a checkout is at, the members of an archive.
    pub commands: &'a dyn Commands,
    /// How an archive is fetched.
    pub http: &'a HttpClient,
    /// The caravan's copy of the version, taken first; none when the controller handed none.
    pub copy: Option<&'a InstallCopy>,
}

impl SourceFetch<'_> {
    /// Where a download lands in the version's folder before it is checked.
    pub(super) const DOWNLOAD: &'static str = ".caravan-download";
    /// Where the copy's wheels lie while the install runs.
    pub(super) const WHEELS: &'static str = ".caravan-wheels";
    pub(super) const TIMEOUT: Duration = Duration::from_secs(60);
    pub(super) const LISTING: Duration = Duration::from_secs(300);
    /// How often a download says how far it is.
    const PROGRESS_BYTES: u64 = 64 << 20;

    /// The source in place: the commit it is at, for a repository; none for the other kinds. The copy's piece first.
    pub fn fetch(&self, source: &EngineSource) -> Result<Option<String>, JobEnd> {
        match source {
            EngineSource::Git { url, tag, commit } => {
                if let Some((copy, piece)) = self.copy.and_then(|copy| copy.piece("git", None).map(|piece| (copy, piece))) {
                    match self.git_from_copy(copy, piece, commit) {
                        Ok(at) => return Ok(Some(at)),
                        Err(why) => self.copy_failed(&piece.name, &why),
                    }
                }
                self.git(url, tag, commit).map(Some)
            }
            EngineSource::Archive { url, sha256, .. } => self.archive(url, sha256).map(|()| None),
            EngineSource::Pip { packages } => self.pip(packages).map(|()| None),
        }
    }

    /// Runs one command in the folder, said first as a shell would show it; one that does not end with 0 ends the install.
    pub fn command(&self, argv: &[&str]) -> Result<(), JobEnd> {
        self.command_with(argv, self.environment)
    }

    /// The same, with `environment`.
    pub fn command_with(&self, argv: &[&str], environment: &BTreeMap<String, String>) -> Result<(), JobEnd> {
        let argv: Vec<String> = argv.iter().map(|word| (*word).to_string()).collect();
        self.out.say(&format!("$ {}", argv.join(" ")));
        match self.out.run(&argv, Some(self.folder), environment) {
            Ok(0) => Ok(()),
            Ok(rc) => Err(JobEnd::failed(rc, format!("{} ended with {rc}", argv.join(" ")))),
            Err(error) => Err(JobEnd::failed(-1, format!("{} did not start: {error}", argv.join(" ")))),
        }
    }

    /// The tag fetched alone, then checked out only when it is at the pinned commit: a tag can move, a commit cannot.
    pub(super) fn git(&self, url: &str, tag: &str, commit: &str) -> Result<String, JobEnd> {
        self.command(&["git", "-c", "init.defaultBranch=caravan", "init", "-q"])?;
        let refspec = format!("+refs/tags/{tag}:refs/tags/{tag}");
        self.command(&["git", "fetch", "--depth", "1", "--no-tags", url, &refspec])?;
        let folder = self.folder.display().to_string();
        let asked =
            self.commands.run(&["git", "-C", &folder, "rev-parse", &format!("refs/tags/{tag}^{{commit}}")], Self::TIMEOUT);
        let at = asked.ok().filter(crate::commands::Ran::ok).map(|ran| ran.stdout.trim().to_string());
        let Some(at) = at else {
            return Err(JobEnd::failed(-1, format!("the tag {tag} was fetched, and git does not say its commit")));
        };
        if at != commit {
            return Err(JobEnd::failed(
                -1,
                format!("the tag {tag} is at {at}, the package pins {commit}: the tag moved, nothing was checked out"),
            ));
        }
        self.out.say(&format!("the tag {tag} is at {commit}, the pinned commit"));
        self.command(&["git", "-c", "advice.detachedHead=false", "checkout", "-q", commit])?;
        Ok(at)
    }

    /// A file beside the source (`[[fetch]]`, #225), into the folder under its own name: kept only when its SHA-256 is the pin — the
    /// copy's, else its author's. A name the source has already is not written over: the package names a file of its own.
    pub fn file(&self, file: &FetchFile) -> Result<(), JobEnd> {
        let target = self.folder.join(&file.name);
        if fs::symlink_metadata(&target).is_ok() {
            return Err(JobEnd::failed(
                -1,
                format!("{} is in the source already: a file beside it is not written over", file.name),
            ));
        }
        let temporary = self.folder.join(Self::DOWNLOAD);
        if let Some((copy, piece)) = self.copy.and_then(|copy| copy.piece("fetch", Some(&file.sha256)).map(|piece| (copy, piece)))
        {
            match self.take_from_copy(copy, piece, &temporary) {
                Ok(()) => return self.keep_file(&temporary, &target, &file.name),
                Err(why) => {
                    self.out.say(&format!("the caravan's copy of {} did not serve: {why}; taking it from its author", file.name))
                }
            }
        }
        let digest = self.download(&file.url, &[], &temporary, &file.name)?;
        if digest != file.sha256 {
            // What failed its pin is not kept: nothing reads it.
            drop(fs::remove_file(&temporary));
            return Err(JobEnd::failed(
                -1,
                format!("{}: its SHA-256 is {digest}, the package pins {}: it was not kept", file.name, file.sha256),
            ));
        }
        self.keep_file(&temporary, &target, &file.name)
    }

    fn keep_file(&self, temporary: &Path, target: &Path, name: &str) -> Result<(), JobEnd> {
        fs::rename(temporary, target).map_err(|error| Self::io(&error))?;
        self.out.say(&format!("{name}: its SHA-256 is the pinned one"));
        Ok(())
    }

    /// The archive fetched beside — from the copy first —, unpacked only when its checksum is the pin and every member stays inside the
    /// folder, then let go.
    fn archive(&self, url: &str, sha256: &str) -> Result<(), JobEnd> {
        let file = self.folder.join(Self::DOWNLOAD);
        if let Some((copy, piece)) = self.copy.and_then(|copy| copy.piece("archive", Some(sha256)).map(|piece| (copy, piece))) {
            match self.take_from_copy(copy, piece, &file) {
                Ok(()) => {
                    self.out.say("the archive's SHA-256 is the pinned one");
                    return self.unpack(&file);
                }
                Err(why) => self.copy_failed(&piece.name, &why),
            }
        }
        let digest = self.download(url, &[], &file, "the archive")?;
        if digest != sha256 {
            // What failed its pin is not kept: nothing reads it.
            drop(fs::remove_file(&file));
            return Err(JobEnd::failed(
                -1,
                format!("the archive's SHA-256 is {digest}, the package pins {sha256}: nothing was unpacked"),
            ));
        }
        self.out.say("the archive's SHA-256 is the pinned one");
        self.unpack(&file)
    }

    /// The archive `file`, its sum checked already: unpacked only when `tar` reads it and every member stays inside the folder, then let go.
    fn unpack(&self, file: &Path) -> Result<(), JobEnd> {
        let mut head = Vec::new();
        fs::File::open(file).and_then(|opened| opened.take(512).read_to_end(&mut head)).map_err(|error| Self::io(&error))?;
        ArchiveKind::check(&head).map_err(|why| JobEnd::failed(-1, why))?;
        let name = file.display().to_string();
        let listing = self.commands.run(&["tar", "-tvf", &name], Self::LISTING).ok().filter(crate::commands::Ran::ok);
        let listing = listing.ok_or_else(|| JobEnd::failed(-1, "tar cannot list the archive"))?;
        let root = Resolved::of(self.folder);
        for line in listing.stdout.lines() {
            ArchiveLine::read(line).check(&root, "engine").map_err(|refused| JobEnd::failed(-1, refused.message))?;
        }
        self.command(&["tar", "-xf", &name, "-C", &root.display().to_string(), "--no-same-owner"])?;
        fs::remove_file(file).map_err(|error| Self::io(&error))
    }

    /// The bytes at `url`, asked with `fields`, into `file`, and their SHA-256 in hex. `what` names them in a refusal: the archive, a file
    /// by its name, the copy's piece.
    pub(super) fn download(&self, url: &str, fields: &[(&str, String)], file: &Path, what: &str) -> Result<String, JobEnd> {
        self.out.say(&format!("fetching {url}"));
        let refused = |words: String| JobEnd::failed(-1, format!("{what} was not fetched: {words}"));
        let mut answer = self.http.following_with(url, fields, Self::TIMEOUT).map_err(|error| refused(error.to_string()))?;
        let total: Option<u64> = answer.head.headers.get("Content-Length").and_then(|said| said.trim().parse().ok());
        let mut output = fs::File::create(file).map_err(|error| Self::io(&error))?;
        let (mut digest, mut block, mut fetched, mut said) = (Sha256::new(), vec![0u8; 1 << 20], 0u64, 0u64);
        loop {
            let count = answer.body.read(&mut block).map_err(|error| refused(error.to_string()))?;
            let Some(part) = block.get(..count).filter(|_| count != 0) else {
                break;
            };
            output.write_all(part).map_err(|error| Self::io(&error))?;
            digest.update(part);
            fetched += count as u64;
            if fetched - said >= Self::PROGRESS_BYTES {
                said = fetched;
                self.out.say(&Self::progress(fetched, total));
            }
        }
        self.out.say(&Self::progress(fetched, total));
        Ok(digest.hex())
    }

    fn progress(fetched: u64, total: Option<u64>) -> String {
        let mib = |bytes: u64| bytes as f64 / f64::from(1u32 << 20);
        match total {
            Some(total) => format!("fetched {:.1} MiB of {:.1} MiB", mib(fetched), mib(total)),
            None => format!("fetched {:.1} MiB", mib(fetched)),
        }
    }

    /// A venv of the engine's own, `venv` in its folder, and the packages of exact versions in it: from the copy's wheels alone first,
    /// from the index when they do not serve.
    fn pip(&self, packages: &[String]) -> Result<(), JobEnd> {
        self.command(&["python3", "-m", "venv", "venv"])?;
        let pip = self.folder.join("venv/bin/pip").display().to_string();
        let mut argv = vec![pip.as_str(), "install", "--no-input", "--disable-pip-version-check"];
        if let Some(wheels) = self.copy.and_then(|copy| self.wheels(copy)) {
            let mut offline = argv.clone();
            let links = wheels.display().to_string();
            offline.extend(["--no-index", "--find-links", links.as_str()]);
            offline.extend(packages.iter().map(String::as_str));
            match self.command(&offline) {
                Ok(()) => return Ok(()),
                Err(end) => self
                    .out
                    .say(&format!("the caravan's copy of the packages did not serve: {}; taking them from the index", end.error)),
            }
        }
        argv.extend(packages.iter().map(String::as_str));
        self.command(&argv)
    }

    pub(super) fn io(error: &std::io::Error) -> JobEnd {
        JobEnd::failed(-1, format!("the folder could not be written: {}", crate::errors::OsWords::of(error)))
    }
}
