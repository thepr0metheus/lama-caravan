//! The versions of one engine's package that stand whole on this machine, `~/engines/<engine>/<version>`, read off their installer's marks:
//! one reading for every part of the scout that runs or reads a version itself rather than through a launcher's line — llama.cpp's servers
//! (`LlamaServers`) and PrismML's runtime (`PrismRuntime`). The marks alone are read, not the folders' sizes: this is asked at every start
//! and every report.

use super::installs::{EngineShelf, MarkState};
use crate::errors::AppError;
use rules::EngineFolder;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// A version installed whole here: its name, its folder and its mark.
#[derive(Debug, Clone)]
pub struct WholeVersion {
    /// The version, as the folder is named: `v1.1.0`.
    pub version: String,
    /// `~/engines/<engine>/<version>`.
    pub folder: PathBuf,
    /// The installer's mark of it (`.caravan-engine.json`): what it was installed from, its commit, when its install ended.
    pub mark: Map<String, Value>,
}

impl WholeVersion {
    /// When its install ended, as its mark says; none for a mark that does not say.
    fn finished_at(&self) -> Option<i64> {
        self.mark.get("finishedAt").and_then(Value::as_i64)
    }
}

/// The version folders of one engine.
#[derive(Debug, Clone)]
pub struct PackageVersions {
    engine: String,
    /// `~/engines/<engine>`.
    root: PathBuf,
}

impl PackageVersions {
    /// The versions of `engine` in the home `home`.
    pub fn of(home: &Path, engine: &str) -> Self {
        Self { engine: engine.to_string(), root: home.join("engines").join(engine) }
    }

    /// The version in `folder` when its mark says it is installed whole.
    fn whole_at(folder: &Path) -> Option<WholeVersion> {
        let mark = EngineShelf::mark(folder).flatten()?;
        let state = mark.get("state").and_then(Value::as_str).and_then(MarkState::of);
        let version = folder.file_name()?.to_string_lossy().into_owned();
        (state == Some(MarkState::Installed)).then(|| WholeVersion { version, folder: folder.to_path_buf(), mark })
    }

    /// The versions installed whole here, by their names; a hidden folder is none of them.
    pub fn whole(&self) -> Vec<WholeVersion> {
        let mut found: Vec<WholeVersion> = fs::read_dir(&self.root)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
            .filter_map(|entry| Self::whole_at(&entry.path()))
            .collect();
        found.sort_by(|left, right| left.version.cmp(&right.version));
        found
    }

    /// The version installed last whole; none when the machine holds no version of the package whole.
    pub fn last(&self) -> Option<WholeVersion> {
        self.whole().into_iter().max_by_key(|version| (version.finished_at(), version.version.clone()))
    }

    /// The version in the folder a start names: a folder of this engine's, its installer's mark saying installed; refused in words
    /// otherwise, never traded for another.
    pub fn named(&self, folder: &Path) -> Result<WholeVersion, AppError> {
        let shown = folder.display();
        let named = folder.file_name().map(|name| name.to_string_lossy().into_owned()).filter(|name| EngineFolder::holds(name));
        if folder.parent() != Some(self.root.as_path()) || named.is_none() {
            return Err(AppError::new(format!("{shown} is no version folder of {}'s package on this machine", self.engine)));
        }
        Self::whole_at(folder).ok_or_else(|| {
            AppError::new(format!(
                "{shown} is not installed whole on this machine: install that version again on /engines, or choose another there"
            ))
        })
    }

    /// What finds a version's process in its command line (`pgrep -f`): the folder of the versions.
    pub fn pattern(&self) -> String {
        format!("{}/", self.root.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TestFolder;
    use serde_json::json;

    fn version(home: &Path, engine: &str, name: &str, state: &str, finished: i64) -> PathBuf {
        let folder = home.join("engines").join(engine).join(name);
        fs::create_dir_all(&folder).unwrap();
        EngineShelf::write_mark(&folder, &json!({"state": state, "finishedAt": finished})).unwrap();
        folder
    }

    #[test]
    fn the_versions_whole_are_read_off_their_marks_and_a_named_one_is_held_to_its_engine() {
        let test = TestFolder::new("package-versions");
        let versions = PackageVersions::of(&test.path, "prism");
        assert!(versions.whole().is_empty() && versions.last().is_none(), "no folder: no version");
        version(&test.path, "prism", "prism-b2", "installed", 20);
        version(&test.path, "prism", "prism-b1", "installed", 10);
        let failed = version(&test.path, "prism", "prism-b3", "failed", 30);
        fs::create_dir_all(test.path.join("engines/prism/.caravan-copy")).unwrap();
        let names: Vec<String> = versions.whole().into_iter().map(|one| one.version).collect();
        assert_eq!(names, ["prism-b1", "prism-b2"], "whole ones by name; a failed and a hidden folder are none");
        assert_eq!(versions.last().unwrap().version, "prism-b2", "the one whose install ended last");
        assert_eq!(versions.named(&test.path.join("engines/prism/prism-b1")).unwrap().version, "prism-b1");
        assert!(versions.named(&failed).unwrap_err().message.contains("is not installed whole"));
        let other = version(&test.path, "llama-server", "v1", "installed", 5);
        assert!(
            versions.named(&other).unwrap_err().message.contains("is no version folder of prism's package"),
            "another engine's"
        );
        assert_eq!(versions.pattern(), format!("{}/", test.path.join("engines/prism").display()));
    }
}
