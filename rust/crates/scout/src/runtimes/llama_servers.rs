//! The `llama.cpp` servers of this machine, one rule for every reader: the build of before its settings name (`llamaServerBin`, the
//! checkout the update job builds) and the versions its package installs (engines/llama-server, `~/engines/llama-server/<version>`, #229),
//! each tree with its server at one place (`rules::LlamaTree`).
//!
//! - A start runs the version the controller names (`engineHome`): the folder of the version in use on this machine, chosen for it or
//!   pinned by the package, where this machine's listing said it stands whole. Without one, the build of before while it is a file. A
//!   named folder that is no version installed whole here is refused, never traded for the build of before: the controller asked for that
//!   version. Which version is in use is the controller's to say (`EngineUse`): nothing here guesses it.
//! - The machine is in the package's hands once it holds a version installed whole (`packaged`): the update job and the archive of the
//!   build of before refuse in words then, and a fresh build of before is no suspect of a crash (builds.rs, suspect.rs).
//! - The help of its flags is read off the version installed last whole, as Strata's is, else the build of before (build_flags.rs).
//! - A process runs a server of this machine when its command line names the build of before or a version's server: a cell found again
//!   after the scout's restart, a stray to reap, a listener to stop.

use super::versions::{PackageVersions, WholeVersion};
use crate::config::ScoutConfig;
use crate::errors::AppError;
use crate::models::fetcher::ModelFetcher;
use rules::{Coerce, EngineFolder, LlamaTree};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The servers.
pub struct LlamaServers {
    config: Arc<ScoutConfig>,
    /// `~/engines/llama-server`: the versions of the package, each a folder with the installer's mark.
    versions: PackageVersions,
}

impl LlamaServers {
    /// The engine whose package installs `llama.cpp`: the runner's id, and its folder under the engines' root.
    pub const ENGINE: &'static str = "llama-server";

    /// The servers of the user whose home is `home`, the build of before as `config` names it.
    pub fn new(config: Arc<ScoutConfig>, home: &Path) -> Self {
        Self { config, versions: PackageVersions::of(home, Self::ENGINE) }
    }

    /// The server of a version of the package.
    pub fn server_of(version: &WholeVersion) -> PathBuf {
        PathBuf::from(LlamaTree::server(&version.folder.display().to_string()))
    }

    /// The build of before as the settings say it: empty when they name none.
    fn said_before(&self) -> String {
        Coerce::strip(&self.config.text("llamaServerBin")).to_string()
    }

    /// The build of before: the server `llamaServerBin` names, when it is a file.
    pub fn before(&self) -> Option<PathBuf> {
        let said = self.said_before();
        let path = ModelFetcher::expanded(&said);
        (!said.is_empty() && path.is_file()).then_some(path)
    }

    /// The server a start runs: the server of the version folder `named` (the start's `engineHome`), else the build of before as the
    /// settings name it. Refused in words: no build of before set; a build of before that is not there on a machine that holds versions of
    /// the package the start does not name. A build of before that is not there on a machine of no version is the process start's to
    /// refuse, as before the package (`llama-server binary not found`).
    pub fn for_start(&self, named: Option<&str>) -> Result<PathBuf, AppError> {
        if let Some(named) = named.map(str::trim).filter(|named| !named.is_empty()) {
            return self.version_server(Path::new(named));
        }
        let said = self.said_before();
        let held = self.whole();
        let path = ModelFetcher::expanded(&said);
        if !said.is_empty() && (path.is_file() || held.is_empty()) {
            return Ok(path);
        }
        let before = if said.is_empty() {
            "no build of before is set (llamaServerBin)".to_string()
        } else {
            format!("{said} is not there")
        };
        let versions = if held.is_empty() {
            "install llama.cpp's package on /engines".to_string()
        } else {
            let names: Vec<&str> = held.iter().map(|one| one.version.as_str()).collect();
            format!("it holds {} of its package, which this start does not name: choose one on /engines", names.join(", "))
        };
        Err(AppError::new(format!("no llama.cpp for this start on this machine: {before}, and {versions}")))
    }

    /// The server of the version folder `folder`: a version of the package installed whole here, its server a file; refused in words
    /// otherwise (`PackageVersions::named`).
    fn version_server(&self, folder: &Path) -> Result<PathBuf, AppError> {
        let server = Self::server_of(&self.versions.named(folder)?);
        if !server.is_file() {
            return Err(AppError::new(format!(
                "{} is not there: the version's install says it is, its build does not",
                server.display()
            )));
        }
        Ok(server)
    }

    /// The server a start of a fork of llama.cpp added by link runs (#322): of the version folder `named` (the start's `engineHome`) of the
    /// package `engine` under `home`, installed whole here, laid out as llama.cpp's tree is (`server_of`). Refused in words: a start that
    /// names no version — this scout knows no build of `engine`, and says it as before, «unknown native runner»; the controller refuses a
    /// fork's start with no version installed before it is sent —, an engine whose id names no folder, a folder that is no version of its
    /// package installed whole, a server its build did not leave.
    pub fn fork_server(home: &Path, engine: &str, named: &str) -> Result<PathBuf, AppError> {
        let named = named.trim();
        if named.is_empty() {
            return Err(AppError::new(format!("unknown native runner: {engine}")));
        }
        if !EngineFolder::holds(engine) {
            return Err(AppError::new(format!("{engine:?} names no engine's folder")));
        }
        let server = Self::server_of(&PackageVersions::of(home, engine).named(Path::new(named))?);
        if !server.is_file() {
            return Err(AppError::new(format!(
                "{} is not there: the version's install says it is, its build does not",
                server.display()
            )));
        }
        Ok(server)
    }

    /// The versions of the package installed whole here, by their names.
    pub fn whole(&self) -> Vec<WholeVersion> {
        self.versions.whole()
    }

    /// The version installed last whole — the one the help of the flags is read off, as Strata's is —; none when the machine holds no
    /// version of the package whole: it runs its build of before.
    pub fn packaged(&self) -> Option<WholeVersion> {
        self.versions.last()
    }

    /// Why the update job and the archive of the build of before do not act on a machine in the package's hands: they would build or
    /// put back a binary no start of its runs; none where the machine holds no version of the package whole.
    pub fn refusal(&self) -> Option<AppError> {
        let held = self.whole();
        if held.is_empty() {
            return None;
        }
        let names: Vec<&str> = held.iter().map(|one| one.version.as_str()).collect();
        Some(AppError::with_status(
            format!(
                "llama.cpp on this machine is installed from its package ({}): its versions are installed, chosen and deleted on /engines, «Machines and versions» — the update job and the archive act on the build of before alone",
                names.join(", ")
            ),
            409,
        ))
    }

    /// Whether `line`, a process's command line, runs a server of this machine: the build of before, or the server of a version folder.
    pub fn runs(&self, line: &str) -> bool {
        self.patterns().iter().any(|pattern| line.contains(pattern.as_str()))
    }

    /// What finds them in a process's command line (`pgrep -f`): the versions' folder, and the build of before as its settings name it.
    pub fn patterns(&self) -> Vec<String> {
        let mut patterns = vec![self.versions.pattern()];
        let before = self.said_before();
        if !before.is_empty() {
            patterns.push(before);
        }
        patterns
    }
}

#[cfg(test)]
mod tests;
