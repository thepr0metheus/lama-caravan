//! Which homes of before stand on this machine (issue #422, plan #383 step B3): the places `rules::HomesBefore` names, read as the rule of
//! an engine's home reads them. A home under the user's home stands while it is a folder — the rule's own fact (`EngineHomeFacts::legacy`,
//! cells/engine_home.sh's `[ -d ]`). A home under the engines' root stands while something in it is no version of a package — the
//! installer's own reading (`EngineShelf::home_before`), so a folder of versions alone is no home of before.
//!
//! Looked at with every report: the owner removes a home by hand, and a report that says a home he removed would send him to it again. A
//! place the owner named instead (`STRATA_HOME`, `llamaServerBin`, `prismRuntimeDir`) is his word, not a home of the table, and is not
//! looked at here.

use crate::runtimes::installs::EngineShelf;
use rules::HomesBefore;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

/// The homes of before of this machine.
pub struct StandingHomes {
    /// The home of the scout's user: the table's folders are under it.
    home: PathBuf,
    /// The engines' root, `~/engines`: the table's roots are under it.
    shelf: Arc<EngineShelf>,
    table: HomesBefore,
}

impl StandingHomes {
    /// The homes under `home`, the user's, and under the root of `shelf`.
    pub fn new(home: PathBuf, shelf: Arc<EngineShelf>) -> Self {
        Self { home, shelf, table: HomesBefore::get() }
    }

    /// The homes of before that stand, `[{engine, path}]`: in the table's order, a home under the user's home before its place under the
    /// engines' root, each path whole. `[]` where none stands: looked at and none found. A folder two engines ran from (`~/seamless-venv`)
    /// stands once for each of them, so each engine's card can say it.
    pub fn standing(&self) -> Value {
        let mut found = Vec::new();
        for home in self.table.homes() {
            let folder = self.home.join(&home.folder);
            let rooted = home.root.as_deref().and_then(|root| self.shelf.home_before(root));
            for place in [folder.is_dir().then_some(folder), rooted].into_iter().flatten() {
                found.push(json!({"engine": home.engine, "path": place.display().to_string()}));
            }
        }
        Value::Array(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::TestFolder;
    use std::fs;

    fn homes(test: &TestFolder) -> StandingHomes {
        StandingHomes::new(test.path.clone(), Arc::new(EngineShelf::new(test.path.join("engines"))))
    }

    fn version(folder: &std::path::Path) {
        fs::create_dir_all(folder).unwrap();
        EngineShelf::write_mark(folder, &json!({"state": "installed"})).unwrap();
    }

    /// A machine laid out as one would be, half moved to packages: each place read as the rules read it, and each said once an engine.
    #[test]
    fn the_homes_that_stand_are_said_and_nothing_else() {
        let test = TestFolder::new("homes-before");
        let at = |place: &str| test.path.join(place);
        fs::create_dir_all(at("wsr/bin")).unwrap();
        fs::create_dir_all(at("seamless-venv/bin")).unwrap();
        // vLLM's venv the scout's update job made in the root (issue #7), and a version of its package beside it: both stand.
        fs::create_dir_all(at("engines/vllm/bin")).unwrap();
        version(&at("engines/vllm/0.30.0"));
        // whisper's folder in the root holds a version alone; moonshine's is an empty folder: neither is a home of before.
        version(&at("engines/whisper/1.2.1"));
        fs::create_dir_all(at("engines/moonshine")).unwrap();
        // A version that happens to be named as a root of the table is a version, not a home.
        version(&at("engines/transcribe/venv"));
        fs::write(at("engines/transcribe/venv/llama-server"), "").unwrap();
        // PersonaPlex's venv of before, made under its package's folder.
        fs::create_dir_all(at("engines/personaplex/venv/bin")).unwrap();
        // A file where a home of before was: no folder, no home.
        fs::write(at("Strata"), "").unwrap();
        let path = |place: &str| at(place).display().to_string();
        assert_eq!(
            homes(&test).standing(),
            json!([
                {"engine": "personaplex", "path": path("engines/personaplex/venv")},
                {"engine": "seamless", "path": path("seamless-venv")},
                {"engine": "translate", "path": path("seamless-venv")},
                {"engine": "vllm", "path": path("engines/vllm")},
                {"engine": "whisper", "path": path("wsr")},
            ])
        );
    }

    #[test]
    fn a_machine_with_none_says_an_empty_list() {
        let test = TestFolder::new("homes-before-none");
        version(&test.path.join("engines/strata/v0.2.19"));
        assert_eq!(homes(&test).standing(), json!([]), "negative: versions alone are no home of before");
        fs::remove_dir_all(test.path.join("engines/strata/v0.2.19")).unwrap();
        fs::create_dir_all(test.path.join("engines/strata/kv-cache")).unwrap();
        let path = test.path.join("engines/strata").display().to_string();
        assert_eq!(homes(&test).standing(), json!([{"engine": "strata", "path": path}]), "what no mark holds stands");
    }
}
