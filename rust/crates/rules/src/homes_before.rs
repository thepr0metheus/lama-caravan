//! The homes of before (issue #422, plan #383 step B3): where the caravan's code names an engine of the catalog as installed before the
//! engine had a package — one table, contract/homes_before.json. Its rows are the launchers' calls of the rule of an engine's home
//! (cells/engine_home.sh, `EngineHome`) and the scout's own places for llama.cpp, its archive of builds, PrismML's runtime and vLLM's
//! venv: scripts/check_engine_home.py holds the table equal to them. The scout says which of the homes stand on its machine
//! (`homesBefore`), so the owner knows where an install of before still stands before the code of before goes (#424–#427).
//!
//! The table names the engines by their ids. It is data of the contract, built into the program, and no code that branches on an engine
//! (scripts/check_engine_names.py reads the code); it goes with the code of before (#427), the day no start runs on a home of before.

use serde_json::Value;

/// One home of before: one place of one engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeBefore {
    /// The package whose engine it holds: the id of its folder in `engines/`.
    pub engine: String,
    /// The home under the home of the scout's user: `wsr`, `.local/share/caravan/prismml` — what the rule of an engine's home calls the
    /// home of before (`EngineHomeFacts::legacy`).
    pub folder: String,
    /// Its name under the engines' root, `~/engines/<root>`, where the rule placed a new home before the engine had a package
    /// (`EngineHome::Root`); none for a home no rule places, PrismML's runtime.
    pub root: Option<String>,
}

/// The table, as the program carries it.
pub struct HomesBefore {
    homes: Vec<HomeBefore>,
}

impl HomesBefore {
    /// contract/homes_before.json, built into the program: a scout reads no file to know where to look.
    pub const SOURCE: &'static str = include_str!("../../../../contract/homes_before.json");

    /// The table built in, in its order.
    #[allow(clippy::expect_used, reason = "built in at compile time, read whole by the tests here, held to the catalog")]
    pub fn get() -> Self {
        let doc: Value = serde_json::from_str(Self::SOURCE).expect("contract/homes_before.json is JSON");
        let rows = doc.get("homes").and_then(Value::as_array).expect("contract/homes_before.json lists its homes");
        let word = |row: &Value, key: &str| row.get(key).and_then(Value::as_str).map(str::to_string);
        let homes = rows
            .iter()
            .map(|row| HomeBefore {
                engine: word(row, "engine").expect("a home of before names its engine"),
                folder: word(row, "folder").expect("a home of before names its folder"),
                root: word(row, "root"),
            })
            .collect();
        Self { homes }
    }

    /// Every home, in the table's order.
    pub fn homes(&self) -> &[HomeBefore] {
        &self.homes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EngineFolder;

    /// A place under a home, as the table may name one: words of a folder each, a hidden one among them (`.local`), never `.`, `..`, an
    /// empty word or a leading `/` — a scout looks at what the table names under its user's home and nowhere above it.
    fn plain(place: &str) -> bool {
        let words: Vec<&str> = place.split('/').collect();
        words.iter().all(|word| {
            let shown = word.strip_prefix('.').unwrap_or(word); // absent-ok: a word with no leading dot is read as it is.
            !matches!(*word, "" | "." | "..") && EngineFolder::holds(shown)
        })
    }

    #[test]
    fn every_home_is_one_engine_s_place_under_a_home() {
        let table = HomesBefore::get();
        assert!(!table.homes().is_empty(), "a table of nothing holds nothing to anything");
        for home in table.homes() {
            assert!(EngineFolder::holds(&home.engine), "{home:?}: the engine names no folder");
            assert!(plain(&home.folder), "{home:?}: the folder is no plain place under the user's home");
            if let Some(root) = &home.root {
                assert!(plain(root) && !root.starts_with('.'), "{home:?}: the root names no plain place under ~/engines");
            }
        }
        let mut pairs: Vec<(&str, &str)> =
            table.homes().iter().map(|home| (home.engine.as_str(), home.folder.as_str())).collect();
        let listed = pairs.len();
        pairs.sort_unstable();
        pairs.dedup();
        assert_eq!(pairs.len(), listed, "one row a place of an engine: a repeated row would be reported twice");
    }

    #[test]
    fn a_place_is_plain_or_it_is_refused() {
        assert!(plain("wsr") && plain(".local/share/caravan/prismml") && plain("omni/venvs/omni-qwen3-omni"));
        for place in ["", "/wsr", "../wsr", "venvs/../wsr", "venvs//omni", "./wsr", "venvs/"] {
            assert!(!plain(place), "negative: {place:?} is no plain place under a home");
        }
    }
}
