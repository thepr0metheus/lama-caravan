//! The engines' catalog compiled into the program (build.rs), as the registry takes from it.

use super::forever::Forever;
use super::{EnginePackage, PackageAssets, PackageFacts, PackageRefusal, PackageRules, Why};
use crate::domain::{engine_icon::EngineIcon, runner::RunnerRow};
use rules::EnginePlan;
use rules::engine_icon::EngineIconFile;
use rules::model_table::ModelTable;
use std::collections::BTreeMap;

/// One package of the shelf, what it says beside its row, the files its cells fetch, and whether a runner of the program took it.
#[cfg_attr(test, derive(Clone))]
struct Shelved {
    id: String,
    row: RunnerRow,
    facts: PackageFacts,
    assets: Vec<&'static str>,
    taken: bool,
}

/// A file of a package's folder: (the folder, its name, its bytes).
type HeldFile = (&'static str, &'static str, &'static [u8]);

/// A package's table of models (`models.table`, #437), read when its row is: the file as its folder holds it, which the import of a set
/// reads (`Runner::weights_table`), and the table it says (`rules::model_table`), which the library, a start and a trial read. A runner
/// of the program may read one beside its package's row the same way (`PackageShelf::held_table`, #529).
#[derive(Debug, Clone, Copy)]
pub(crate) struct TableAsset {
    /// The file's text: compiled in with the catalog (build.rs), no copy of it.
    pub text: &'static str,
    /// The table it says.
    pub models: &'static ModelTable,
}

impl TableAsset {
    /// The table `name` of the package `id`, from the files of its folder; refused by the package's file, at the place `at` of it that
    /// names the table, where the folder lacks it or the table does not read: a cell would start on a field no table answers.
    fn read(at: &str, id: &str, name: &str, held: &[HeldFile]) -> Result<Self, PackageRefusal> {
        let refuse = |detail| PackageRefusal::at(at, Why::Asset, detail).of(&PackageShelf::file(id));
        let (_, _, bytes) = held
            .iter()
            .find(|(engine, file, _)| *engine == id && *file == name)
            .ok_or_else(|| refuse(format!("{name} is missing from its package folder")))?;
        let text = std::str::from_utf8(bytes).map_err(|error| refuse(format!("{name}: {error}")))?;
        Self::of(text).map_err(|error| refuse(format!("{name}: {error}")))
    }

    /// A table's text, read for good with the table it says; the words of why it does not read. The tests of this crate read each text
    /// once (`ReadOnce`, #759).
    pub(crate) fn of(text: &'static str) -> Result<Self, String> {
        let read = || Ok(Self { text, models: Forever::one(ModelTable::read(text)?) });
        #[cfg(test)]
        let read = || super::tests::ReadOnce::table(text, read);
        read()
    }
}

/// The catalog's packages, read, as the registry takes them: a runner of the program that serves a package takes its row by the
/// engine's id, a package no class took goes to the runner of its kind (`serve_left`: the reader of its start line, a fork of
/// llama.cpp, #398), and a package nothing starts is refused when the registry is done: it would be a tab drawn as an engine that starts.
#[cfg_attr(test, derive(Clone))]
pub struct PackageShelf {
    packages: Vec<Shelved>,
    /// The files of the packages' folders: the catalog's, compiled in; none for the packages of a test.
    held: &'static [HeldFile],
}

impl PackageShelf {
    /// (folder, description) of every `engines/<id>/engine.toml`, as build.rs found them.
    pub(crate) const BUILT_IN: &'static [(&'static str, &'static str)] =
        include!(concat!(env!("OUT_DIR"), "/engine_packages.rs"));
    /// (folder, name, bytes) of every other file of the catalog's folders, as build.rs found them: what a package hands a scout.
    pub(super) const BUILT_IN_FILES: &'static [HeldFile] = include!(concat!(env!("OUT_DIR"), "/engine_files.rs"));

    /// Every package of the catalog, read, with the files of its folder: the first that does not read refuses the shelf, by its file and
    /// its place. The program reads it once, at its start; the tests of this crate, whose registries are thousands, once for all of them
    /// (`ReadOnce`, #759).
    pub fn built_in() -> Result<Self, PackageRefusal> {
        let read = || Self::with_files(Self::BUILT_IN, Self::BUILT_IN_FILES);
        #[cfg(test)]
        let read = || super::tests::ReadOnce::shelf(read);
        read()
    }

    /// Each icon comes from the regular file bundled with its own manifest.
    pub(super) fn with_files(texts: &[(&str, &str)], held: &'static [HeldFile]) -> Result<Self, PackageRefusal> {
        let mut shelf = Self::of(texts)?;
        shelf.held = held;
        for package in &mut shelf.packages {
            if let Some(name) = package.row.model_table {
                package.row.table = Some(TableAsset::read("models.table", &package.id, name, held)?);
            }
            let Some(name) = package.facts.icon.as_deref().filter(|name| EngineIconFile::accepts(name)) else { continue };
            let refuse = |detail| PackageRefusal::at("engine.icon", Why::Asset, detail).of(&Self::file(&package.id));
            let (_, _, bytes) = shelf
                .held
                .iter()
                .find(|(id, file, _)| *id == package.id && *file == name)
                .ok_or_else(|| refuse(format!("{name} is missing from its package folder")))?;
            package.facts.icon_image = Some(EngineIcon::image(bytes).map_err(|error| refuse(error.message))?);
        }
        Ok(shelf)
    }

    /// The packages of `texts`, (folder, description) each: the catalog's, or a test's.
    pub fn of(texts: &[(&str, &str)]) -> Result<Self, PackageRefusal> {
        let rules = PackageRules::program()?;
        let packages = texts
            .iter()
            .map(|(id, text)| {
                let package = EnginePackage::read(&Self::file(id), id, text, &rules)?;
                Ok(Shelved {
                    id: (*id).to_string(),
                    row: package.row(),
                    assets: package.assets(),
                    facts: package.into_facts(),
                    taken: false,
                })
            })
            .collect::<Result<Vec<_>, PackageRefusal>>()?;
        Ok(Self { packages, held: &[] })
    }

    /// A table of models a runner of the program reads beside the row of the package `id` (#529): the file `name` of the package's
    /// folder, which its `[assets]` name, read as `models.table` is. For a runner whose model field names a file, not a word of a table
    /// — Strata's, of its Qwen4 builds —, so that the library and an agent's import read the table and the field stays the package's.
    /// None from a shelf that holds no files, a test's (`of`); refused by the package's file where its folder lacks the file or the
    /// table does not read.
    pub(crate) fn held_table(&self, id: &str, name: &str) -> Result<Option<TableAsset>, PackageRefusal> {
        if self.held.is_empty() {
            return Ok(None);
        }
        TableAsset::read("assets.files", id, name, self.held).map(Some)
    }

    pub(in crate::domain::runner) fn file(id: &str) -> String {
        format!("engines/{id}/engine.toml")
    }

    /// The row of the engine `id`, for the runner of the program that serves it. A package the catalog lacks, or one taken already,
    /// is refused by its file.
    pub fn take(&mut self, id: &str) -> Result<RunnerRow, PackageRefusal> {
        let file = Self::file(id);
        let Some(shelved) = self.packages.iter_mut().find(|shelved| shelved.id == id) else {
            return Err(
                PackageRefusal::at("", Why::Missing, "the program's runner of this engine reads its row from it").of(&file)
            );
        };
        if shelved.taken {
            return Err(PackageRefusal::at("", Why::Twice, "one engine, one runner").of(&file));
        }
        shelved.taken = true;
        Ok(shelved.row)
    }

    /// The catalog's tab of the package whose cells keep their model in `field` (`models.model_field`), ahead of the packages the
    /// registry takes by their start line alone: the speech tabs keep their places by it, and name no engine (#382).
    pub(in crate::domain::runner) fn take_field(&mut self, field: &str) -> Result<RunnerRow, PackageRefusal> {
        let id = self.packages.iter().find(|package| package.row.model_field == Some(field)).map(|package| package.row.id);
        let Some(id) = id else {
            return Err(
                PackageRefusal::at("models.model_field", Why::Missing, format!("no package for the {field} tab")).of("engines/")
            );
        };
        self.take(id)
    }

    /// The plans a scout installs from, by the engine's id: the packages that say a source.
    pub fn plans(&self) -> BTreeMap<String, EnginePlan> {
        self.packages.iter().filter_map(|shelved| Some((shelved.id.clone(), shelved.facts.plan.clone()?))).collect()
    }

    /// What each package says beside its row, by the engine's id: its licence, its plan, its words (#224).
    pub fn facts(&self) -> BTreeMap<String, PackageFacts> {
        self.packages.iter().map(|shelved| (shelved.id.clone(), shelved.facts.clone())).collect()
    }

    /// The files the packages' cells fetch: each package's list, and the bytes of its folder's own files. A file of a folder that no list
    /// of its package names, or a name two folders hold, refuses the shelf.
    pub fn assets(&self) -> Result<PackageAssets, PackageRefusal> {
        let groups = self.packages.iter().map(|shelved| (shelved.id.clone(), shelved.assets.clone())).collect();
        let held: Vec<_> = self
            .held
            .iter()
            .copied()
            .filter(|(id, name, _)| {
                !self.packages.iter().any(|package| {
                    package.id == *id
                        && package.facts.icon_image.is_some()
                        && package.facts.icon.as_deref() == Some(*name)
                        && !package.assets.contains(name)
                })
            })
            .collect();
        PackageAssets::of(groups, &held)
    }

    /// The ids of the shelf, in the catalog's order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.packages.iter().map(|shelved| shelved.id.as_str())
    }

    /// The packages no runner of the program took, each handed to `serve` in the catalog's order: the runner `serve` makes of a row takes
    /// its package, and a package it makes none of is left for `finish` to refuse. A refusal of `serve` names the package's file.
    pub fn serve_left<T>(
        &mut self,
        serve: impl Fn(RunnerRow) -> Result<Option<T>, PackageRefusal>,
    ) -> Result<Vec<T>, PackageRefusal> {
        let mut served = Vec::new();
        for shelved in self.packages.iter_mut().filter(|shelved| !shelved.taken) {
            if let Some(runner) = serve(shelved.row).map_err(|refusal| refusal.of(&Self::file(&shelved.id)))? {
                shelved.taken = true;
                served.push(runner);
            }
        }
        Ok(served)
    }

    /// Done taking: a package nothing took is refused by its file.
    pub fn finish(self) -> Result<(), PackageRefusal> {
        match self.packages.iter().find(|shelved| !shelved.taken) {
            Some(left) => Err(PackageRefusal::at(
                "",
                Why::Untaken,
                "no runner of the program takes it, it says no start line ([start]) and its cells are not llama.cpp's \
                 (cell.llama_config): nothing would start its cells",
            )
            .of(&Self::file(&left.id))),
            None => Ok(()),
        }
    }
}
