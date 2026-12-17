//! A repository looked at before an engine is added by link (#224, docs/engine-packages.md): its tags with the commits they stand at, and
//! the files at the root of one tag that say what the engine is — its own package (`caravan-engine.toml`), its licence, the start of its
//! README, and the names of the root's files, which say how it is built. The controller reads them into a package or a draft; the scout
//! only fetches and reads.
//!
//! Nothing of the repository runs, and nothing of it is written where it could: the tag is cloned without a checkout and without its
//! blobs, with no hook of anybody's, and each file is read as git keeps it (`cat-file`). The clone goes when the files are read, on every
//! way out; what a scout that stopped mid-look left goes with the next look. Git asks for no password on a terminal there is none of, and
//! ssh asks for none either: a private repository is read with the key of the scout's own user, or not at all.

use crate::commands::{Commands, NoAnswer, Ran};
use crate::errors::AppError;
use net::Base64Std;
use os::clock::Clock;
use rules::{Coerce, PinForms, engine_icon::EngineIconFile};
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering as Atomic};
use std::time::{Duration, UNIX_EPOCH};

/// A repository's tag and the commit it stands at: an annotated tag by the commit it peels to, the one an install pins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoTag {
    /// The tag.
    pub tag: String,
    /// Its commit.
    pub commit: String,
}

/// The tags `git ls-remote --tags` says, newest first.
pub struct TagListing;

impl TagListing {
    /// The tags of `listing`. A line that names no tag or no commit is passed over: git writes none such.
    pub fn read(listing: &str) -> Vec<RepoTag> {
        let mut tags: Vec<RepoTag> = Vec::new();
        for line in listing.lines() {
            let Some((commit, name)) = line.split_once('\t') else { continue };
            let Some(name) = name.trim().strip_prefix("refs/tags/") else { continue };
            let (tag, peeled) = name.strip_suffix("^{}").map_or((name, false), |tag| (tag, true));
            let commit = commit.trim();
            if tag.is_empty() || !PinForms::commit(commit) {
                continue;
            }
            match tags.iter_mut().find(|known| known.tag == tag) {
                Some(known) if peeled => known.commit = commit.to_string(),
                Some(_) => {}
                None => tags.push(RepoTag { tag: tag.to_string(), commit: commit.to_string() }),
            }
        }
        tags.sort_by(|left, right| Self::order(&right.tag, &left.tag));
        tags
    }

    /// `left` against `right` by the numbers in their names, then by their words: `v0.2.17` after `v0.2.9`, `b4012` after `b998`, and a
    /// pre-release (`v1.0-rc1`) before its release (`v1.0`).
    pub fn order(left: &str, right: &str) -> Ordering {
        let (one, other) = (Self::parts(left), Self::parts(right));
        for (a, b) in one.iter().zip(other.iter()) {
            let by = match (a, b) {
                (Part::Number(a), Part::Number(b)) => a.cmp(b),
                (Part::Word(a), Part::Word(b)) => a.cmp(b),
                (Part::Number(_), Part::Word(_)) => Ordering::Greater,
                (Part::Word(_), Part::Number(_)) => Ordering::Less,
            };
            if by != Ordering::Equal {
                return by;
            }
        }
        let rest = |longer: &[Part], shorter: usize| match longer.get(shorter) {
            Some(Part::Word(word)) if word.starts_with(['-', '~']) => Ordering::Less,
            _ => Ordering::Greater,
        };
        match one.len().cmp(&other.len()) {
            Ordering::Greater => rest(&one, other.len()),
            Ordering::Less => rest(&other, one.len()).reverse(),
            Ordering::Equal => left.cmp(right),
        }
    }

    fn parts(tag: &str) -> Vec<Part> {
        let mut parts = Vec::new();
        let mut rest = tag;
        while let Some(first) = rest.chars().next() {
            let digits = first.is_ascii_digit();
            let end = rest.find(|letter: char| letter.is_ascii_digit() != digits).unwrap_or(rest.len());
            let (part, after) = rest.split_at(end);
            parts.push(match part.parse::<u64>() {
                Ok(number) if digits => Part::Number(number),
                _ => Part::Word(part.to_string()),
            });
            rest = after;
        }
        parts
    }
}

/// A run of a tag's name: digits as a number, or the letters between them.
enum Part {
    Number(u64),
    Word(String),
}

/// The clone of one look: its folder goes when the look ends, on every way out.
struct LookFolder {
    path: PathBuf,
}

impl Drop for LookFolder {
    fn drop(&mut self) {
        // A clone that cannot be removed now is removed by the next look (`RepoLook::sweep`).
        drop(fs::remove_dir_all(&self.path));
    }
}

/// The looks of this machine.
pub struct RepoLook {
    commands: Arc<dyn Commands>,
    /// Where a clone lies while its files are read: `~/engines/.caravan-look`, a folder the installer's shelf never shows (it has no mark).
    root: PathBuf,
    clock: Arc<dyn Clock>,
    /// What git runs with besides the scout's own environment, as `env` takes it (`NAME=value` each): a test's home of its own.
    environment: Vec<String>,
    /// Which clone of this scout's a look is: two looks at once never share a folder.
    count: AtomicU64,
}

impl RepoLook {
    /// Git as a look runs it: no hook of anybody's, and ssh that asks for no password; nor does git, on a terminal there is none of.
    const GIT: [&'static str; 5] = ["git", "-c", "core.hooksPath=/dev/null", "-c", "core.sshCommand=ssh -o BatchMode=yes"];
    const LIST: Duration = Duration::from_secs(60);
    const CLONE: Duration = Duration::from_secs(240);
    const READ: Duration = Duration::from_secs(60);
    /// The newest tags said; how many more there are is said beside them.
    const TAGS: usize = 100;
    /// The names of the root's files said: a repository's root is a short list.
    const FILES: usize = 300;
    /// An engine's own package, in its repository.
    const PACKAGE: &'static str = "caravan-engine.toml";
    const PACKAGE_BYTES: usize = 64 * 1024;
    const LICENSE_BYTES: usize = 32 * 1024;
    const README_BYTES: usize = 6 * 1024;
    /// The names a licence goes by, in the order one is taken: the first file whose name starts with one of them, in capitals.
    const LICENSES: [&'static str; 3] = ["LICENSE", "LICENCE", "COPYING"];
    /// What a look that stopped half-way left is this old before the next look takes it away.
    const STALE: f64 = 1800.0;

    /// The looks under `root`, `~/engines/.caravan-look`; git runs with `environment` laid over the scout's own.
    pub fn new(root: PathBuf, commands: Arc<dyn Commands>, clock: Arc<dyn Clock>, environment: &[(&str, &str)]) -> Self {
        let mut words = vec!["GIT_TERMINAL_PROMPT=0".to_string()];
        words.extend(environment.iter().map(|(name, value)| format!("{name}={value}")));
        Self { commands, root, clock, environment: words, count: AtomicU64::new(0) }
    }

    /// `{url, tag?}`: the repository at `url` looked at, at `tag` or at its newest tag. Refused: an address or a tag that is no word, or one
    /// that git would take for an option (400); no git on this machine (409); a repository git cannot read — it is not there, it asks for
    /// what the scout has not — (409, in git's words); a repository with no tag (409); no such tag (404); a tag that moved while it was
    /// looked at (409).
    pub fn look(&self, body: &Map<String, Value>) -> Result<Value, AppError> {
        let url = Self::word(body, "url")?.ok_or_else(|| AppError::new("url is required: the repository to look at"))?;
        let asked = Self::word(body, "tag")?;
        let tags = TagListing::read(&self.git(&["ls-remote", "--tags", &url], Self::LIST, "list its tags")?.stdout);
        let chosen = match &asked {
            Some(tag) => tags
                .iter()
                .find(|known| &known.tag == tag)
                .ok_or_else(|| AppError::with_status(format!("{url} has no tag {tag}"), 404))?,
            None => tags.first().ok_or_else(|| {
                AppError::with_status(format!("{url} has no tag: a version is a tag the caravan pins, at its commit"), 409)
            })?,
        };
        self.sweep();
        let folder = self.folder()?;
        let at = folder.path.display().to_string();
        let (tag, address) = (chosen.tag.as_str(), url.as_str());
        let clone =
            ["clone", "--quiet", "--no-checkout", "--depth", "1", "--filter=blob:none", "--branch", tag, address, at.as_str()];
        self.git(&clone, Self::CLONE, "clone its tag")?;
        let commit = self.git(&["-C", &at, "rev-parse", "HEAD"], Self::READ, "say the tag's commit")?.stdout.trim().to_string();
        if commit != chosen.commit {
            return Err(AppError::with_status(
                format!("the tag {} moved while it was looked at: {} a moment ago, {commit} now", chosen.tag, chosen.commit),
                409,
            ));
        }
        let files = self.files(&at)?;
        let read = |name: Option<&String>, most: usize| self.text(&at, name, most);
        let license = files.iter().find(|name| Self::LICENSES.iter().any(|word| name.to_uppercase().starts_with(word)));
        let readme = Self::readme_of(&files);
        let package = read(files.iter().find(|name| name.as_str() == Self::PACKAGE), Self::PACKAGE_BYTES)?;
        let icon = self.icon(&at, &files, &package);
        Ok(json!({
            "ok": true, "url": url, "tag": chosen.tag, "commit": commit,
            "tags": tags.iter().take(Self::TAGS).map(|tag| json!({"tag": tag.tag, "commit": tag.commit})).collect::<Vec<_>>(),
            "moreTags": tags.len().saturating_sub(Self::TAGS),
            "files": files.iter().take(Self::FILES).collect::<Vec<_>>(),
            "package": package,
            "iconFile": icon,
            "license": read(license, Self::LICENSE_BYTES)?,
            "readme": read(readme, Self::README_BYTES)?,
        }))
    }

    /// A word of the body: one, with no space or control in it and no leading `-` git would read as an option; none when it is not said.
    fn word(body: &Map<String, Value>, key: &str) -> Result<Option<String>, AppError> {
        let said = Coerce::stripped(body.get(key));
        if said.is_empty() {
            return Ok(None);
        }
        if said.starts_with('-') || said.chars().any(|letter| letter.is_whitespace() || letter.is_control()) {
            return Err(AppError::new(format!("{key} is one word, and no option: {said:?}")));
        }
        Ok(Some(said))
    }

    /// Git, as a look runs it, `doing` what it was asked for the words of its failure.
    fn git(&self, argv: &[&str], timeout: Duration, doing: &str) -> Result<Ran, AppError> {
        let mut words: Vec<&str> = vec!["env"];
        words.extend(self.environment.iter().map(String::as_str));
        words.extend_from_slice(&Self::GIT);
        words.extend_from_slice(argv);
        match self.commands.run(&words, timeout) {
            Ok(ran) if ran.ok() => Ok(ran),
            Ok(ran) => {
                let said = ran.stderr.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("").trim().to_string();
                let said = if said.is_empty() { format!("it ended with {}", ran.code_word()) } else { said };
                Err(AppError::with_status(format!("git could not {doing}: {said}"), 409))
            }
            Err(NoAnswer::NotFound) => Err(AppError::with_status("this machine has no git: its owner installs it", 409)),
            Err(NoAnswer::TimedOut) => {
                Err(AppError::with_status(format!("git could not {doing} in {}s", timeout.as_secs()), 409))
            }
            Err(NoAnswer::Failed(words)) => Err(AppError::with_status(format!("git did not start: {words}"), 409)),
        }
    }

    /// The files at the root of the tag, by name, in git's order; folders and links are no files read.
    fn files(&self, at: &str) -> Result<Vec<String>, AppError> {
        let listing = self.git(&["-C", at, "ls-tree", "-z", "HEAD"], Self::READ, "list the root")?.stdout;
        Ok(listing
            .split('\0')
            .filter_map(|entry| {
                let (head, name) = entry.split_once('\t')?;
                (head.split_whitespace().nth(1) == Some("blob") && head.starts_with("100")).then(|| name.to_string())
            })
            .collect())
    }

    /// The repository's main README, none when it has none: the name is README, whatever the case, with at most one extension.
    /// A translation (`README.ja.md`, `README_zh.md`) has its language between the name and the extension — and git sorts a Japanese
    /// one before the plain one, so the first README found was the Japanese one, and the master wrote its words into the English
    /// card (#295, mw00/project-maya). Nothing main-named, the first that starts with README is read: a repository that carries
    /// only a translation has that one, and not an absence.
    fn readme_of(files: &[String]) -> Option<&String> {
        let readme = |name: &str| name.to_uppercase().starts_with("README");
        let main = |name: &str| Path::new(name).file_stem().is_some_and(|stem| stem.eq_ignore_ascii_case("README"));
        files.iter().find(|name| readme(name) && main(name)).or_else(|| files.iter().find(|name| readme(name)))
    }

    /// `{file, text}` of the root's file `name`, its first `most` bytes; none for no such file.
    fn text(&self, at: &str, name: Option<&String>, most: usize) -> Result<Value, AppError> {
        let Some(name) = name else { return Ok(Value::Null) };
        let said =
            self.git(&["-C", at, "cat-file", "blob", &format!("HEAD:{name}")], Self::READ, &format!("read {name}"))?.stdout;
        // absent-ok: 0 is a boundary of every text, so the search always finds one.
        let cut = (0..=most.min(said.len())).rev().find(|end| said.is_char_boundary(*end)).unwrap_or(0);
        Ok(json!({"file": name, "text": said.get(..cut).unwrap_or(""), "whole": cut == said.len()}))
    }

    /// Read only the regular blob named by the manifest, at the same immutable HEAD as the look.
    fn icon(&self, at: &str, files: &[String], package: &Value) -> Option<Value> {
        if package.get("whole").and_then(Value::as_bool) != Some(true) {
            return None;
        }
        let doc = package.get("text")?.as_str()?.parse::<toml::Table>().ok()?;
        let name = doc.get("engine")?.get("icon")?.as_str()?;
        if !EngineIconFile::accepts(name) || !files.iter().any(|file| file == name) {
            return None;
        }
        let object = format!("HEAD:{name}");
        let size = self.git(&["-C", at, "cat-file", "-s", &object], Self::READ, "measure its icon").ok()?;
        let size = size.stdout.trim().parse::<usize>().ok()?;
        if !(1..=EngineIconFile::BYTES).contains(&size) {
            return None;
        }
        let mut words: Vec<&str> = vec!["env"];
        words.extend(self.environment.iter().map(String::as_str));
        words.extend_from_slice(&Self::GIT);
        words.extend_from_slice(&["-C", at, "cat-file", "blob", &object]);
        let bytes = self.commands.run_bytes(&words, Self::READ).ok()?;
        if bytes.code != Some(0) || bytes.stdout.len() != size {
            return None;
        }
        Some(json!({"name": name, "data": Base64Std::encode(&bytes.stdout)}))
    }

    /// A new folder for one clone.
    fn folder(&self) -> Result<LookFolder, AppError> {
        let number = self.count.fetch_add(1, Atomic::Relaxed);
        let path = self.root.join(format!("look-{}-{number}", self.clock.epoch() as i64));
        fs::create_dir_all(&self.root)
            .map_err(|error| AppError::with_status(format!("{}: {error}", self.root.display()), 500))?;
        Ok(LookFolder { path })
    }

    /// What looks that stopped half-way left: every clone older than `STALE`, gone.
    fn sweep(&self) {
        let now = self.clock.epoch();
        for entry in fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let modified = entry.metadata().and_then(|meta| meta.modified()).ok();
            let age = modified.and_then(|at| at.duration_since(UNIX_EPOCH).ok()).map(|at| now - at.as_secs_f64());
            if age.is_some_and(|age| age > Self::STALE) && Self::is_clone(&entry.path()) {
                // One that cannot go now goes with a later look.
                drop(fs::remove_dir_all(entry.path()));
            }
        }
    }

    fn is_clone(path: &Path) -> bool {
        path.is_dir() && path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("look-"))
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
