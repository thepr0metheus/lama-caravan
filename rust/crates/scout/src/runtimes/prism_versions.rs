//! PrismML's versions of its package on this machine (engines/prism, #229): `~/engines/prism/<version>`, each the release's archive
//! unpacked, its one top folder holding the server with its own ggml beside it (`rules::PrismTree`). A start runs the version its start
//! names (`engineHome`), refused in words where that version is not whole here; a start that names none runs the runtime of before
//! (prism.rs). The help of the fork's flags is read off the version installed last (build_flags.rs).

use crate::errors::AppError;
use crate::runtimes::versions::{PackageVersions, WholeVersion};
use rules::PrismTree;
use std::fs;
use std::path::{Path, PathBuf};

/// The versions.
pub struct PrismVersions {
    versions: PackageVersions,
}

impl PrismVersions {
    /// The engine whose package installs the runtime: the runner's id, and its folder under the engines' root.
    pub const ENGINE: &'static str = "prism";

    /// The versions in the home `home`.
    pub fn of(home: &Path) -> Self {
        Self { versions: PackageVersions::of(home, Self::ENGINE) }
    }

    /// The server a start runs: of the version folder `named` names (the start's `engineHome`), refused in words where that version is not
    /// whole here or its release holds no server; "" where the start names none — the launch fetches the runtime of before then.
    pub fn for_start(&self, named: &str) -> Result<String, AppError> {
        let named = named.trim();
        if named.is_empty() {
            return Ok(String::new());
        }
        let version = self.versions.named(Path::new(named))?;
        let server = Self::server_in(&version.folder).ok_or_else(|| {
            AppError::new(format!(
                "{named} holds no release's server ({}/{}): the version's install says it is whole, its folder does not",
                PrismTree::TOP,
                PrismTree::SERVER
            ))
        })?;
        Ok(server.display().to_string())
    }

    /// The server of the release unpacked in a version's folder: in its one top folder; none where there is not exactly one such folder
    /// with the server in it.
    pub fn server_in(folder: &Path) -> Option<PathBuf> {
        let tops: Vec<PathBuf> = fs::read_dir(folder)
            .ok()?
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(PrismTree::TOP_PREFIX))
            .map(|entry| entry.path().join(PrismTree::SERVER))
            .filter(|server| server.is_file())
            .collect();
        let [server] = tops.as_slice() else { return None };
        Some(server.clone())
    }

    /// The version installed last whole — the one the help of the flags is read off —; none where no version is whole.
    pub fn packaged(&self) -> Option<WholeVersion> {
        self.versions.last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtimes::installs::EngineShelf;
    use crate::tests::TestFolder;
    use serde_json::json;

    #[test]
    fn a_start_runs_the_server_of_the_named_version_s_release_or_says_why_not() {
        let test = TestFolder::new("prism-versions");
        let versions = PrismVersions::of(&test.path);
        assert_eq!(versions.for_start("  ").unwrap(), "", "no version named: the runtime of before, which the launch fetches");
        let folder = test.path.join("engines/prism/prism-b10743-adfffbe");
        fs::create_dir_all(folder.join("llama-prism-b10743-adfffbe")).unwrap();
        let named = folder.display().to_string();
        assert!(versions.for_start(&named).unwrap_err().message.contains("is not installed whole"), "no mark: not whole");
        EngineShelf::write_mark(&folder, &json!({"state": "installed", "finishedAt": 5})).unwrap();
        assert!(versions.for_start(&named).unwrap_err().message.contains("holds no release's server"), "a mark and no server");
        let server = folder.join("llama-prism-b10743-adfffbe/llama-server");
        fs::write(&server, "").unwrap();
        assert_eq!(versions.for_start(&named).unwrap(), server.display().to_string());
        assert_eq!(versions.packaged().unwrap().version, "prism-b10743-adfffbe");
        fs::create_dir_all(folder.join("llama-other")).unwrap();
        fs::write(folder.join("llama-other/llama-server"), "").unwrap();
        assert!(PrismVersions::server_in(&folder).is_none(), "negative: two releases in one folder are no one's server");
        let elsewhere = test.path.join("engines/llama-server/v1.1.0");
        fs::create_dir_all(&elsewhere).unwrap();
        assert!(
            versions.for_start(&elsewhere.display().to_string()).unwrap_err().message.contains("is no version folder of prism")
        );
    }
}
