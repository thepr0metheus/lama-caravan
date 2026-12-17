//! Where a start finds its engine on the machine: one rule for the cells' launchers (`cells/engine_home.sh`, which each of them sources)
//! and for the scout's readers (`ScoutPaths::package_home`), held to one table, contract/engine_home.json (issues #7 and #229).
//!
//! An engine's folder under the engines' root, `~/engines/<id>`, holds the versions of its package, `~/engines/<id>/<version>`, each
//! marked by the scout's installer (#222) — or, for an engine installed before it had a package, its home of before: a venv, a checkout,
//! a release folder. Never both in one folder: a home made among the versions mixes two installs, and removing the old one takes the
//! versions with it (the conflict !747 named). So the rule names the version folder a start is given before any home of before, and
//! makes no home of before where a package's versions stand; the scout's installer refuses the other way round, a version where a home
//! of before stands.

/// What the rule weighs, each read on the machine by its caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineHomeFacts {
    /// The owner named a place for the engine (`STRATA_HOME` and its kind): his word wins.
    pub said: bool,
    /// The start names the version folder of the package it runs on (`CARAVAN_ENGINE_HOME`).
    pub package: bool,
    /// The engine's home of before is a folder on the machine: `~/Strata`, `~/moonshine-venv`.
    pub legacy: bool,
    /// The engine's folder under the root holds a version of its package: a folder in it with the installer's mark.
    pub versions: bool,
}

/// The place a start runs its engine from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineHome {
    /// The place the owner named.
    Said,
    /// The version folder the start names.
    Package,
    /// The home of before, where the engine stays installed.
    Legacy,
    /// `~/engines/<name>`: a home of before made in the common root, for an engine whose folder holds no package's version.
    Root,
    /// None: the engine's folder holds a package's versions, the start names none of them, and no home of before is made among them.
    Taken,
}

impl EngineHome {
    /// The environment variable a start names the version folder in: the controller exports it into a cell's start line when the machine
    /// says the package's version is installed, and a launcher passes it to the rule.
    pub const ENV: &'static str = "CARAVAN_ENGINE_HOME";
    /// The installer's mark in a version's folder (`EngineShelf`): what makes a folder a package's version and not a home of before.
    pub const MARK: &'static str = ".caravan-engine.json";

    /// The place `facts` give, in the rule's order: the owner's word, the version folder the start names, the home of before while it is
    /// there, and only then the common root — unless a package's versions stand there.
    pub fn of(facts: EngineHomeFacts) -> Self {
        if facts.said {
            Self::Said
        } else if facts.package {
            Self::Package
        } else if facts.legacy {
            Self::Legacy
        } else if facts.versions {
            Self::Taken
        } else {
            Self::Root
        }
    }

    /// Its word in the table.
    pub fn word(self) -> &'static str {
        match self {
            Self::Said => "said",
            Self::Package => "package",
            Self::Legacy => "legacy",
            Self::Root => "root",
            Self::Taken => "taken",
        }
    }

    /// The engine a home's name is of, whose folder under the root holds its package's versions: `personaplex` of `personaplex/venv`, one
    /// engine with several folders.
    pub fn engine(name: &str) -> &str {
        name.split_once('/').map_or(name, |(engine, _)| engine)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: EngineHomeFacts = EngineHomeFacts { said: false, package: false, legacy: false, versions: false };

    #[test]
    fn each_fact_takes_the_place_of_those_after_it() {
        assert_eq!(EngineHome::of(EngineHomeFacts { said: true, package: true, legacy: true, versions: true }), EngineHome::Said);
        assert_eq!(EngineHome::of(EngineHomeFacts { package: true, legacy: true, versions: true, ..NONE }), EngineHome::Package);
        assert_eq!(EngineHome::of(EngineHomeFacts { legacy: true, versions: true, ..NONE }), EngineHome::Legacy);
        assert_eq!(EngineHome::of(EngineHomeFacts { versions: true, ..NONE }), EngineHome::Taken);
        assert_eq!(EngineHome::of(NONE), EngineHome::Root, "negative: nothing said and nothing there is the common root");
    }

    #[test]
    fn a_home_s_name_is_of_the_engine_of_its_first_folder() {
        assert_eq!(EngineHome::engine("personaplex/venv"), "personaplex");
        assert_eq!(EngineHome::engine("omni/venvs/omni-x"), "omni");
        assert_eq!(EngineHome::engine("strata"), "strata", "negative: a name of one folder is its engine");
    }
}
