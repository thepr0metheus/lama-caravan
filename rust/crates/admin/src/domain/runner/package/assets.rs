//! The files a package hands a scout before a cell of its engine starts (`[assets]`, #229): its launcher and the wrapper of its server,
//! in the package's own folder `engines/<id>/` and compiled into the program with the catalog (build.rs), and the caravan's shared cell
//! files it names from `cells/` (`engine_home.sh`), which the controller reads off its disk as it reads every cell file. The scout lays
//! them all side by side in its `$HOME`, so one name is one file wherever the repository keeps it.

use super::forever::Forever;
use super::{PackageRefusal, Why};
use std::collections::BTreeMap;
use toml::{Table, Value as Toml};

/// What a package's `[assets]` says: the names, in its order.
pub(super) struct AssetsReading;

impl AssetsReading {
    /// The package's own description, which is no file of a cell.
    const DESCRIPTION: &'static str = "engine.toml";

    /// The names `doc` lists, held to the format already; none when it lists none. The description is refused: a scout would lay it in
    /// `$HOME` and run nothing of it.
    pub(super) fn of(doc: &Table) -> Result<Vec<&'static str>, PackageRefusal> {
        let said = doc.get("assets").and_then(Toml::as_table).and_then(|assets| assets.get("files")).and_then(Toml::as_array);
        let names: Vec<&str> = said.into_iter().flatten().filter_map(Toml::as_str).collect();
        if let Some(at) = names.iter().position(|name| *name == Self::DESCRIPTION) {
            return Err(PackageRefusal::at(
                format!("assets.files[{}]", at + 1),
                Why::Asset,
                "the package's description is no file of a cell",
            ));
        }
        Ok(names.into_iter().map(Forever::text).collect())
    }
}

/// The cells' files of the catalog: each package's list, and the bytes of the files the packages' folders hold.
#[derive(Debug, Default)]
pub struct PackageAssets {
    groups: Vec<(String, Vec<&'static str>)>,
    files: BTreeMap<&'static str, &'static [u8]>,
}

impl PackageAssets {
    /// The lists `groups`, (engine, names) each, and the files of the packages' folders `held`, (engine, name, bytes) each: a file is a
    /// name of its own package's list, and one name is one file — a scout keeps one `$HOME`.
    pub(super) fn of(
        groups: Vec<(String, Vec<&'static str>)>,
        held: &[(&'static str, &'static str, &'static [u8])],
    ) -> Result<Self, PackageRefusal> {
        let mut files = BTreeMap::new();
        for (engine, name, bytes) in held {
            let file = format!("engines/{engine}/engine.toml");
            if !groups.iter().any(|(id, names)| id == engine && names.contains(name)) {
                return Err(PackageRefusal::at(
                    "assets.files",
                    Why::Asset,
                    format!("{name} of its folder is in no list: no scout fetches it"),
                )
                .of(&file));
            }
            if files.insert(*name, *bytes).is_some() {
                return Err(PackageRefusal::at(
                    "assets.files",
                    Why::Asset,
                    format!("{name} is a file of two packages: a scout keeps one file of a name"),
                )
                .of(&file));
            }
        }
        Ok(Self { groups, files })
    }

    /// Each package's list of the files its cells fetch, in the catalog's order: the packages that list any.
    pub fn groups(&self) -> impl Iterator<Item = (&str, &[&'static str])> {
        self.groups.iter().filter(|(_, names)| !names.is_empty()).map(|(id, names)| (id.as_str(), names.as_slice()))
    }

    /// The files the packages' folders hold, by name.
    pub fn files(&self) -> impl Iterator<Item = (&'static str, &'static [u8])> + '_ {
        self.files.iter().map(|(name, bytes)| (*name, *bytes))
    }

    /// The bytes of the file `name` of a package's folder; none for a name no package holds (the caravan's `cells/` may).
    pub fn file(&self, name: &str) -> Option<&'static [u8]> {
        self.files.get(name).copied()
    }
}
