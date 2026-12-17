//! The pieces of a version's copy a scout makes for the caravan's NAS (#225): what needs git and pip, which the controller's image does
//! not have. A repository's snapshot — the tag fetched and checked out at the pinned commit exactly as an install does it, its submodules
//! beside it, packed whole with its `.git` — and the wheels of the version: those its venvs hold when the version is installed whole on
//! this machine (exact versions, as they were installed, each from the index it came from: `VenvPackages`, #323), else, for a source of
//! pip packages, those pip downloads for its pins. What the copy says of the version's Python packages goes with the pieces (`Wheels`):
//! held, and which of them the wheels do not hold; none to hold; or unsaid — nothing on this machine says which it takes. Made in a
//! folder of their own, `~/engines/.caravan-copy`, and taken from there by the controller, which checks each by the SHA-256 said here.
//! The pieces a SHA-256 pins in the package are the controller's to fetch: none of them is made here.

use super::source::SourceFetch;
use super::venv_packages::{VenvPackages, WheelWant};
use crate::commands::{Commands, Ran};
use crate::http_client::HttpClient;
use crate::runtimes::job::{JobEnd, JobOutput, JobWork};
use net::Sha256;
use rules::{EnginePlan, EngineSource};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// A package the wheels do not hold, and why.
struct Left {
    name: String,
    why: String,
}

/// What a copy says of the version's Python packages (#323): the controller keeps it in the copy's inventory, and a copy that does not
/// hold them all says so rather than `whole`.
enum Wheels {
    /// Kept in the piece, for the Python a venv says (none when it says none); `left`, the packages they do not hold.
    Held { python: Option<String>, left: Vec<Left> },
    /// The version takes none, in words: installed whole here, it holds no venv.
    None(String),
    /// Nothing here says which it takes, in words.
    Unsaid(String),
}

impl Wheels {
    fn json(&self) -> Value {
        match self {
            Self::Held { left, .. } => {
                let left: Vec<Value> = left.iter().map(|one| json!({"name": one.name, "why": one.why})).collect();
                json!({"state": "held", "left": left})
            }
            Self::None(why) => json!({"state": "none", "why": why}),
            Self::Unsaid(why) => json!({"state": "unsaid", "why": why}),
        }
    }
}

/// The copy's pieces being made.
pub struct MakeWork {
    /// The version.
    pub plan: EnginePlan,
    /// Where they are made: `~/engines/.caravan-copy`, empty at the start.
    pub staging: PathBuf,
    /// The version's folder when it is installed whole here: its venvs give the wheels.
    pub installed: Option<PathBuf>,
    /// The questions to the machine's tools.
    pub commands: Arc<dyn Commands>,
    /// What a fetch of git needs to be given.
    pub http: Arc<HttpClient>,
    /// What every command runs with.
    pub environment: BTreeMap<String, String>,
}

impl MakeWork {
    /// What the job leaves for the controller: the pieces, each with its SHA-256 and its size.
    pub const PIECES: &'static str = "pieces.json";
    const SNAPSHOT: &'static str = "source.tar.gz";
    const WHEELS: &'static str = "wheels.tar";
    /// The folder the wheels are gathered in before they are packed.
    const WHEELS_FOLDER: &'static str = "wheels";
    const FREEZE: Duration = Duration::from_secs(120);
    /// How deep a venv lies in a version's folder: `.venv`, `venv`, a release's own `<release>/venv`.
    const VENV_DEPTH: usize = 3;

    fn made(&self, out: &JobOutput<'_>) -> Result<(Vec<Value>, Wheels), JobEnd> {
        out.say(&format!("making the pieces of {}'s copy a scout makes, in {}", self.plan.tag(), self.staging.display()));
        let mut pieces = Vec::new();
        if let EngineSource::Git { url, tag, commit } = &self.plan.source {
            pieces.push(self.snapshot(out, url, tag, commit)?);
        }
        let wheels = self.wheels(out)?;
        if let Wheels::Held { python, .. } = &wheels {
            pieces.push(self.packed(out, python.as_deref())?);
        }
        if pieces.is_empty() {
            out.say("nothing for a scout to make: the controller fetches what the package pins itself");
        }
        Ok((pieces, wheels))
    }

    fn fetch<'a>(&'a self, out: &'a JobOutput<'a>, folder: &'a Path) -> SourceFetch<'a> {
        SourceFetch {
            out,
            folder,
            environment: &self.environment,
            commands: self.commands.as_ref(),
            http: &self.http,
            copy: None,
        }
    }

    /// The tag fetched and checked out at the pinned commit as an install does it, its submodules beside it, packed whole with its `.git`:
    /// an install from the copy unpacks it and asks git itself whether it is the pinned commit (copy.rs).
    fn snapshot(&self, out: &JobOutput<'_>, url: &str, tag: &str, commit: &str) -> Result<Value, JobEnd> {
        let clone = self.staging.join("source");
        fs::create_dir_all(&clone).map_err(|error| SourceFetch::io(&error))?;
        let fetch = self.fetch(out, &clone);
        let at = fetch.git(url, tag, commit)?;
        if clone.join(".gitmodules").is_file() {
            fetch.command(&["git", "submodule", "update", "--init", "--recursive", "--depth", "1"])?;
        }
        let file = self.staging.join(Self::SNAPSHOT);
        fetch.command(&["tar", "-czf", &file.display().to_string(), "."])?;
        fs::remove_dir_all(&clone).map_err(|error| SourceFetch::io(&error))?;
        Self::piece(&file, json!({"kind": "git", "name": Self::SNAPSHOT, "commit": at}))
    }

    /// The version's wheels: of its venvs when it is installed whole here, else of a pip source's pins; what the copy says of them
    /// when it holds none.
    fn wheels(&self, out: &JobOutput<'_>) -> Result<Wheels, JobEnd> {
        let folder = self.staging.join(Self::WHEELS_FOLDER);
        match (&self.installed, &self.plan.source) {
            (Some(installed), _) => self.frozen(out, installed, &folder),
            (None, EngineSource::Pip { packages }) => self.downloaded(out, packages, &folder),
            (None, _) => {
                let why = format!(
                    "{} is not installed whole on this machine, and its source is no pip packages: nothing here says which Python \
                     packages it takes",
                    self.plan.tag()
                );
                out.say(&format!("no wheels: {why}"));
                Ok(Wheels::Unsaid(why))
            }
        }
    }

    /// The wheels gathered, packed into one piece with the Python they are for and how many they are.
    fn packed(&self, out: &JobOutput<'_>, python: Option<&str>) -> Result<Value, JobEnd> {
        let folder = self.staging.join(Self::WHEELS_FOLDER);
        let count = fs::read_dir(&folder).map(|entries| entries.flatten().count()).map_err(|error| SourceFetch::io(&error))?;
        let file = self.staging.join(Self::WHEELS);
        self.fetch(out, &folder).command(&["tar", "-cf", &file.display().to_string(), "."])?;
        Self::piece(&file, json!({"kind": "wheels", "name": Self::WHEELS, "python": python, "count": count}))
    }

    /// The wheels of every venv of the installed version, into `into`, for the Python of its first venv; none when it holds no venv.
    /// Each package as its venv's own Python says it, downloaded from the index it came from (`VenvPackages`) by a pip of the job's own
    /// made from that Python: a venv uv made has none (#323). What the wheels cannot hold is named, and so is what pip found nowhere.
    fn frozen(&self, out: &JobOutput<'_>, installed: &Path, into: &Path) -> Result<Wheels, JobEnd> {
        let venvs = Self::venvs(installed, 0);
        if venvs.is_empty() {
            let why = format!("{} holds no venv", installed.display());
            out.say(&format!("no wheels: {why}"));
            return Ok(Wheels::None(why));
        }
        fs::create_dir_all(into).map_err(|error| SourceFetch::io(&error))?;
        let mut left = Vec::new();
        for (at, venv) in venvs.iter().enumerate() {
            let packages = self.packages(venv)?;
            let mut wanted: BTreeMap<Option<String>, Vec<(String, String)>> = BTreeMap::new();
            let mut own = 0;
            for package in &packages.packages {
                match packages.want(package, installed) {
                    WheelWant::Download { line, index } => wanted.entry(index).or_default().push((package.name.clone(), line)),
                    WheelWant::Own => own += 1,
                    WheelWant::Tool => {}
                    WheelWant::Left(why) => left.push(Left { name: package.name.clone(), why }),
                }
            }
            let count: usize = wanted.values().map(Vec::len).sum();
            out.say(&format!("{}: {count} packages at exact versions, {own} of the version's own folder", venv.display()));
            let pip = self.pip_beside(out, venv, at)?;
            let mut refused = Vec::new();
            for (index, lines) in &wanted {
                refused.extend(self.downloaded_from(out, &pip, index.as_deref(), lines, into)?);
            }
            if let Some(first) = refused.first().filter(|_| refused.len() == count) {
                return Err(JobEnd::failed(
                    -1,
                    format!("pip downloaded none of the wheels of {}: {}", venv.display(), first.why),
                ));
            }
            left.extend(refused);
        }
        for one in &left {
            out.say(&format!("the wheels hold no {}: {}", one.name, one.why));
        }
        Ok(Wheels::Held { python: venvs.first().and_then(|venv| Self::python_of(venv)), left })
    }

    /// The packages of `venv`, as its own Python says them, with the lock of its uv project when one lies beside it.
    fn packages(&self, venv: &Path) -> Result<VenvPackages, JobEnd> {
        let interpreter = venv.join("bin/python").display().to_string();
        let said =
            self.commands.run(&[interpreter.as_str(), "-I", "-c", VenvPackages::PROGRAM], Self::FREEZE).ok().filter(Ran::ok);
        let said =
            said.ok_or_else(|| JobEnd::failed(-1, format!("the Python of {} did not say its packages", venv.display())))?;
        let lock = venv.parent().map(|project| project.join(VenvPackages::LOCK)).filter(|lock| lock.is_file());
        let lock = lock.map(fs::read_to_string).transpose().map_err(|error| SourceFetch::io(&error))?;
        VenvPackages::read(&said.stdout, lock.as_deref()).map_err(|why| JobEnd::failed(-1, format!("{}: {why}", venv.display())))
    }

    /// A pip of the job's own, made from `venv`'s Python: wheels for that Python, and no pip of the venv asked.
    fn pip_beside(&self, out: &JobOutput<'_>, venv: &Path, at: usize) -> Result<String, JobEnd> {
        let helper = self.staging.join(format!("pip-{}", at + 1));
        let interpreter = venv.join("bin/python").display().to_string();
        self.fetch(out, &self.staging).command(&[interpreter.as_str(), "-m", "venv", &helper.display().to_string()])?;
        Ok(helper.join("bin/python").display().to_string())
    }

    /// `lines` — each a package's name and its requirement — downloaded into `into` by `pip` from `index`, the machine's own when none,
    /// as one list; when pip refuses the list, each line alone, so that a package pip finds nowhere is named rather than the copy lost:
    /// the packages it did not download, with why.
    fn downloaded_from(
        &self,
        out: &JobOutput<'_>,
        pip: &str,
        index: Option<&str>,
        lines: &[(String, String)],
        into: &Path,
    ) -> Result<Vec<Left>, JobEnd> {
        let list = self.staging.join("wanted.txt");
        let text: Vec<&str> = lines.iter().map(|(_, line)| line.as_str()).collect();
        fs::write(&list, text.join("\n") + "\n").map_err(|error| SourceFetch::io(&error))?;
        let (into, list) = (into.display().to_string(), list.display().to_string());
        let mut argv =
            vec![pip, "-m", "pip", "download", "--no-input", "--disable-pip-version-check", "--no-deps", "-d", into.as_str()];
        argv.extend(index.map(|index| ["--index-url", index]).into_iter().flatten());
        let fetch = self.fetch(out, &self.staging);
        if fetch.command(&[argv.as_slice(), &["-r", list.as_str()]].concat()).is_ok() {
            return Ok(Vec::new());
        }
        out.say(&format!("pip refused the list of {} packages: each of them alone", lines.len()));
        let from = match index {
            Some(index) => format!(" from {index}"),
            None => String::new(),
        };
        let refused = lines.iter().filter_map(|(name, line)| {
            let why = fetch.command(&[argv.as_slice(), &[line.as_str()]].concat()).err()?.error;
            Some(Left { name: name.clone(), why: format!("pip did not download {line}{from}: {why}") })
        });
        Ok(refused.collect())
    }

    /// The pins of a pip source and what they depend on, as pip downloads them for this machine's Python, into `into`: through a venv of
    /// the job's own, as an install makes one.
    fn downloaded(&self, out: &JobOutput<'_>, packages: &[String], into: &Path) -> Result<Wheels, JobEnd> {
        let fetch = self.fetch(out, &self.staging);
        fetch.command(&["python3", "-m", "venv", "venv"])?;
        let pip = self.staging.join("venv/bin/pip").display().to_string();
        let into = into.display().to_string();
        let mut argv = vec![pip.as_str(), "download", "--no-input", "--disable-pip-version-check", "-d", into.as_str()];
        argv.extend(packages.iter().map(String::as_str));
        fetch.command(&argv)?;
        Ok(Wheels::Held { python: Self::python_of(&self.staging.join("venv")), left: Vec::new() })
    }

    /// The venvs under `folder` — a folder with `pyvenv.cfg` (PEP 405) —, no deeper than `VENV_DEPTH`, none inside another.
    fn venvs(folder: &Path, depth: usize) -> Vec<PathBuf> {
        if folder.join("pyvenv.cfg").is_file() {
            return vec![folder.to_path_buf()];
        }
        if depth == Self::VENV_DEPTH {
            return Vec::new();
        }
        let mut inner: Vec<PathBuf> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect();
        inner.sort();
        inner.iter().flat_map(|inner| Self::venvs(inner, depth + 1)).collect()
    }

    /// The Python of a venv, as its `pyvenv.cfg` says it (`version = 3.12.3`); none when it does not: the wheels are then for a Python
    /// nobody said, which the inventory says so.
    fn python_of(venv: &Path) -> Option<String> {
        let said = fs::read_to_string(venv.join("pyvenv.cfg")).ok()?;
        let line = said
            .lines()
            .find_map(|line| line.split_once('=').filter(|(key, _)| matches!(key.trim(), "version" | "version_info")));
        line.map(|(_, value)| value.trim().to_string()).filter(|value| !value.is_empty())
    }

    /// `facts` of the file `file`, with its SHA-256 and its size.
    fn piece(file: &Path, mut facts: Value) -> Result<Value, JobEnd> {
        let mut opened = fs::File::open(file).map_err(|error| SourceFetch::io(&error))?;
        let (mut digest, mut block, mut bytes) = (Sha256::new(), vec![0u8; 1 << 20], 0u64);
        loop {
            let count = opened.read(&mut block).map_err(|error| SourceFetch::io(&error))?;
            let Some(part) = block.get(..count).filter(|_| count != 0) else {
                break;
            };
            digest.update(part);
            bytes += count as u64;
        }
        rules::Coerce::put(&mut facts, "sha256", json!(digest.hex()));
        rules::Coerce::put(&mut facts, "bytes", json!(bytes));
        Ok(facts)
    }
}

impl JobWork for MakeWork {
    fn work(self: Box<Self>, out: &JobOutput<'_>) -> JobEnd {
        let (pieces, wheels) = match self.made(out) {
            Ok(made) => made,
            Err(end) => {
                out.say(&format!("the copy of {} was not made: {}", self.plan.tag(), end.error));
                return end;
            }
        };
        let said = json!({"engine": self.plan.engine, "version": self.plan.version(), "pieces": pieces, "wheels": wheels.json()});
        match fs::write(self.staging.join(Self::PIECES), said.to_string()) {
            Ok(()) => {
                out.say(&format!("made {} pieces of {}'s copy", pieces.len(), self.plan.tag()));
                JobEnd::ran(0)
            }
            Err(error) => JobEnd::failed(-1, format!("the pieces' list was not written: {error}")),
        }
    }
}
