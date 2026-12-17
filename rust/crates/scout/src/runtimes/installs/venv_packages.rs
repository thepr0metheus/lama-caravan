//! What a copy's wheels take of one venv (#323). Its packages are read by its own Python (`importlib.metadata`), from the `.dist-info`
//! that pip and uv both write: a venv uv made has no pip to ask for `pip freeze`, and is read as one pip made. Each package is then
//! downloaded from the index it came from: a uv project's lock names the index of each of its packages (`uv.lock`), and a version of
//! the PyTorch index, `torch==2.9.0+cu128`, is no version of PyPI; a package no lock names is of the machine's own index. A package
//! installed from an address is downloaded from that address. What the wheels cannot hold is named with why, never dropped.

use rules::PinForms;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// One package of a venv.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VenvPackage {
    /// Its name, as its metadata says it; empty when it says none.
    pub name: String,
    /// Its version; empty when it says none.
    pub version: String,
    /// Where it came from when not from an index: its `direct_url.json` (PEP 610).
    pub from: Option<Value>,
}

/// What the wheels do with one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WheelWant {
    /// pip downloads it: the requirement — `name==version`, `name @ address` — and the index it is on; none for the machine's own.
    Download {
        /// The requirement.
        line: String,
        /// The index; none for the machine's own.
        index: Option<String>,
    },
    /// The version's own folder holds it: the snapshot carries it, and an install from the copy installs it from there.
    Own,
    /// A venv made from the copy brings its own: what `ensurepip` of its Python installs — pip, and setuptools below Python 3.12.
    Tool,
    /// The wheels cannot hold it, and why.
    Left(String),
}

/// The packages of one venv, and the indexes of its uv project's lock.
#[derive(Debug)]
pub struct VenvPackages {
    /// Its Python's version, major and minor: what `ensurepip` brings depends on it.
    python: (u64, u64),
    /// Its packages, each name once: the first one a name is met under, as Python imports it.
    pub packages: Vec<VenvPackage>,
    /// The index of each package the lock names, by its normal name and its version; empty for a venv of no lock.
    indexes: BTreeMap<(String, String), String>,
}

impl VenvPackages {
    /// What a venv's Python runs to say its version and its packages — the name, the version and the `direct_url.json` of each —, as
    /// JSON.
    pub const PROGRAM: &'static str = "import importlib.metadata as m, json, sys\n\
        print(json.dumps({'python': list(sys.version_info[:2]), 'packages': \
        [[d.metadata['Name'], d.version, d.read_text('direct_url.json')] for d in m.distributions()]}))";
    /// The Python from which `ensurepip` brings pip alone: below it, setuptools too.
    const PIP_ALONE: (u64, u64) = (3, 12);
    /// The file a uv project keeps its lock in, beside its venv.
    pub const LOCK: &'static str = "uv.lock";
    /// How uv's lock names PyPI: a package of it is of the machine's own index, which may be a mirror of it.
    const PYPI: &'static str = "https://pypi.org/simple";

    /// The packages a venv's Python said (`said`, the output of `PROGRAM`), with `lock`, the text of its uv project's lock when there is
    /// one. Refused in words: an output or a lock that does not read.
    pub fn read(said: &str, lock: Option<&str>) -> Result<Self, String> {
        let said: Value = serde_json::from_str(said.trim()).map_err(|error| format!("its packages do not read: {error}"))?;
        let parts =
            said.get("python").and_then(Value::as_array).map(|parts| parts.iter().filter_map(Value::as_u64).collect::<Vec<_>>());
        let python = match parts.as_deref() {
            Some([major, minor]) => (*major, *minor),
            _ => return Err("its packages do not read: no version of Python is said".to_string()),
        };
        let rows = said.get("packages").and_then(Value::as_array).ok_or("its packages do not read: no list of them")?;
        let mut seen = std::collections::BTreeSet::new();
        let mut packages = Vec::new();
        for row in rows {
            // absent-ok: a package whose metadata says no name or no version is kept empty, and `want` leaves it, named so.
            let text = |at: usize| row.get(at).and_then(Value::as_str).unwrap_or_default().to_string();
            let from = row.get(2).and_then(Value::as_str).and_then(|said| serde_json::from_str(said).ok());
            let package = VenvPackage { name: text(0), version: text(1), from };
            if package.name.is_empty() || seen.insert(Self::normal(&package.name)) {
                packages.push(package);
            }
        }
        // absent-ok: a venv of no lock names no index of its own for any package: each is of the machine's own index.
        let indexes = lock.map(Self::indexes).transpose()?.unwrap_or_default();
        Ok(Self { python, packages, indexes })
    }

    /// The index of each package a uv lock says is of one, by its normal name and its version.
    fn indexes(lock: &str) -> Result<BTreeMap<(String, String), String>, String> {
        let doc = lock.parse::<toml::Table>().map_err(|error| format!("{} does not read: {error}", Self::LOCK))?;
        let listed = doc.get("package").and_then(toml::Value::as_array).into_iter().flatten();
        Ok(listed
            .filter_map(|package| {
                let text = |name: &str| package.get(name).and_then(toml::Value::as_str);
                let registry = package.get("source").and_then(|source| source.get("registry")).and_then(toml::Value::as_str)?;
                Some(((Self::normal(text("name")?), text("version")?.to_string()), registry.to_string()))
            })
            .collect())
    }

    /// What the wheels do with `package`, of the version installed whole in `installed`.
    pub fn want(&self, package: &VenvPackage, installed: &Path) -> WheelWant {
        let (name, version) = (package.name.as_str(), package.version.as_str());
        if name.is_empty() || version.is_empty() {
            return WheelWant::Left("its metadata says no name or no version".to_string());
        }
        let normal = Self::normal(name);
        if normal == "pip" || (normal == "setuptools" && self.python < Self::PIP_ALONE) {
            return WheelWant::Tool;
        }
        if let Some(from) = &package.from {
            return Self::from_address(name, from, installed);
        }
        let line = format!("{name}=={version}");
        if !PinForms::pin(&line) {
            return WheelWant::Left(format!("{line} is no pin pip reads"));
        }
        let index = self.indexes.get(&(Self::normal(name), version.to_string()));
        WheelWant::Download { line, index: index.filter(|index| index.trim_end_matches('/') != Self::PYPI).cloned() }
    }

    /// What the wheels do with a package that came from an address (`from`, its `direct_url.json`): a folder of the version is its own,
    /// an archive at an address of the web is downloaded from there; a repository, another folder, a file of this machine are left.
    fn from_address(name: &str, from: &Value, installed: &Path) -> WheelWant {
        let Some(url) = from.get("url").and_then(Value::as_str) else {
            return WheelWant::Left("its direct_url.json says no address".to_string());
        };
        if from.get("dir_info").is_some() {
            if url.strip_prefix("file://").is_some_and(|path| Path::new(path).starts_with(installed)) {
                return WheelWant::Own;
            }
            return WheelWant::Left(format!("installed from the folder {url}"));
        }
        if from.get("vcs_info").is_some() {
            return WheelWant::Left(format!("installed from the repository {url}"));
        }
        let web = url.starts_with("https://") || url.starts_with("http://");
        if from.get("archive_info").is_some() && web && PinForms::name(name) && !url.chars().any(char::is_whitespace) {
            return WheelWant::Download { line: format!("{name} @ {url}"), index: None };
        }
        WheelWant::Left(format!("installed from {url:?}, an address pip is not given here"))
    }

    /// A name as PEP 503 compares names: in small letters, each run of `-`, `_` and `.` one `-`.
    fn normal(name: &str) -> String {
        let mut out = String::new();
        for letter in name.chars() {
            if "-_.".contains(letter) {
                if !out.ends_with('-') {
                    out.push('-');
                }
            } else {
                out.push(letter.to_ascii_lowercase());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;
    use serde_json::json;

    const INSTALLED: &str = "/e/engines/sample/1";

    fn want(packages: &VenvPackages, at: usize) -> WheelWant {
        packages.want(&packages.packages[at], Path::new(INSTALLED))
    }

    fn download(line: &str, index: Option<&str>) -> WheelWant {
        WheelWant::Download { line: line.to_string(), index: index.map(str::to_string) }
    }

    /// Issue #323: the packages of a venv uv made, as its Python says them, each downloaded from the index its lock names — PyTorch's
    /// for a version PyPI does not have, the machine's own for PyPI's and for a package no lock names; an archive from its address.
    #[test]
    fn each_package_is_downloaded_from_the_index_its_lock_names_and_an_archive_from_its_address() {
        let flash = r#"{"url": "https://github.com/x/flash/releases/download/v2/flash_attn-2.8.3-cp312-linux_x86_64.whl", "archive_info": {}}"#;
        let said = json!({"python": [3, 12], "packages": [
            ["torch", "2.9.0+cu128", null],
            ["Numpy", "2.1.0", null],
            ["flash_attn", "2.8.3", flash],
            ["late", "1.0", null],
            ["pip", "25.0", null],
            ["numpy", "1.0", null],
            ["setuptools", "80.9.0", null],
        ]});
        let lock = "version = 1\n\
            [[package]]\nname = \"torch\"\nversion = \"2.9.0+cu128\"\nsource = { registry = \"https://download.pytorch.org/whl/cu128\" }\n\
            [[package]]\nname = \"torch\"\nversion = \"2.9.0\"\nsource = { registry = \"https://pypi.org/simple\" }\n\
            [[package]]\nname = \"numpy\"\nversion = \"2.1.0\"\nsource = { registry = \"https://pypi.org/simple/\" }\n\
            [[package]]\nname = \"gr00t\"\nversion = \"0.1.0\"\nsource = { editable = \".\" }\n";
        let packages = VenvPackages::read(&said.to_string(), Some(lock)).unwrap();
        assert_eq!(packages.packages.len(), 6, "numpy once: the first name met, as Python imports it");
        assert_eq!(want(&packages, 0), download("torch==2.9.0+cu128", Some("https://download.pytorch.org/whl/cu128")));
        assert_eq!(want(&packages, 1), download("Numpy==2.1.0", None), "PyPI is the machine's own index");
        let address = "flash_attn @ https://github.com/x/flash/releases/download/v2/flash_attn-2.8.3-cp312-linux_x86_64.whl";
        assert_eq!(want(&packages, 2), download(address, None));
        assert_eq!(want(&packages, 3), download("late==1.0", None), "a package no lock names is of the machine's own index");
        assert_eq!(want(&packages, 4), WheelWant::Tool);
        assert_eq!(
            want(&packages, 5),
            download("setuptools==80.9.0", None),
            "Python 3.12 brings pip alone: setuptools is the version's"
        );
        let older = said.to_string().replace("[3,12]", "[3,11]");
        assert_eq!(
            want(&VenvPackages::read(&older, None).unwrap(), 5),
            WheelWant::Tool,
            "below 3.12 ensurepip brings setuptools too"
        );
        let unlocked = VenvPackages::read(&said.to_string(), None).unwrap();
        assert_eq!(want(&unlocked, 0), download("torch==2.9.0+cu128", None), "negative: no lock, no index of its own");
        assert!(VenvPackages::read(&said.to_string(), Some("[[package")).unwrap_err().starts_with("uv.lock does not read"));
        assert!(VenvPackages::read("pip: no module", None).unwrap_err().starts_with("its packages do not read"));
        let unsaid = VenvPackages::read(r#"{"packages": []}"#, None).unwrap_err();
        assert_eq!(unsaid, "its packages do not read: no version of Python is said", "negative");
    }

    /// The version's own folder installed in place is the snapshot's to carry; a repository, another folder, a file of this machine and a
    /// package of no name are left, each with why — the copy says it does not hold them.
    #[test]
    fn what_the_wheels_cannot_hold_is_left_with_why_and_the_version_s_own_folder_is_its_own() {
        let own = format!(r#"{{"url": "file://{INSTALLED}/repo", "dir_info": {{"editable": true}}}}"#);
        let said = json!({"python": [3, 12], "packages": [
            ["sample", "0.1.0", own],
            ["other", "1.0", r#"{"url": "file:///home/x/other", "dir_info": {}}"#],
            ["vcs", "1.0", r#"{"url": "https://github.com/x/vcs.git", "vcs_info": {"vcs": "git", "commit_id": "abc"}}"#],
            ["local", "1.0", r#"{"url": "file:///tmp/local-1.0.whl", "archive_info": {}}"#],
            [null, "1.0", null],
            ["odd", "1 .0", null],
        ]});
        let packages = VenvPackages::read(&said.to_string(), None).unwrap();
        assert_eq!(want(&packages, 0), WheelWant::Own);
        assert_eq!(want(&packages, 1), WheelWant::Left("installed from the folder file:///home/x/other".to_string()));
        assert_eq!(want(&packages, 2), WheelWant::Left("installed from the repository https://github.com/x/vcs.git".to_string()));
        let file = "installed from \"file:///tmp/local-1.0.whl\", an address pip is not given here";
        assert_eq!(want(&packages, 3), WheelWant::Left(file.to_string()));
        assert_eq!(want(&packages, 4), WheelWant::Left("its metadata says no name or no version".to_string()));
        assert_eq!(want(&packages, 5), WheelWant::Left("odd==1 .0 is no pin pip reads".to_string()));
    }
}
