//! What lies in the models folder, out of one walk, for what the words of a build alone do not say (#768): whether the name of a file tells it from
//! every other one, and by which other paths a file is reached.
//!
//! A start may read a copy of a library's file elsewhere on its machine, and its words say that place: a table that lies beside no model, copied to
//! a home folder. Nothing of such a path is the library's but the file's name. Where one file bears it, that is the file the copy was made of; of two,
//! nobody here can say which.
//!
//! A library may hold links, and a build reads a model through one: it names a path no walk goes, and the clean-up asks of the one the file lies at
//! (`links`). The links of a library elsewhere are told by the last look at it (`StoreRegistry::links`, #787).

use super::ModelGc;
use super::texts::BuildTexts;
use crate::app::App;
use crate::models::stores::StoreRegistry;
use crate::models::walk::{Met, RelPath, Walker};
use rules::{Coerce, StorePath};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod links;
use links::Link;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// Every path of the library that ends in one name, of a file and of a link apart: a link is no other file.
#[derive(Debug, Default, Clone)]
struct Namesakes {
    files: BTreeSet<String>,
    links: BTreeSet<String>,
}

/// The files of the library by their names, and its links.
#[derive(Debug, Default, Clone)]
pub(super) struct Shelf {
    /// The folder of the library, by its real path and by the one the settings say, and those of the libraries elsewhere: a link says a place by any of them.
    roots: Vec<PathBuf>,
    /// Every path of the library that is no folder, a link and a hidden one too, as a text says it (`BuildTexts::plain`), and how many files the walk met
    /// there, less the parts that went since: the parts of a split model are one path.
    places: BTreeMap<String, usize>,
    /// Those of whom it is known that they are folders though nothing is known in them: a model's folder a row of a library names, and one that does not
    /// read.
    folders: BTreeSet<String>,
    /// The paths each name stands at. Every part of a split model is one name and one path (`BuildTexts::plain`).
    named: BTreeMap<String, Namesakes>,
    links: Vec<Link>,
    /// The paths the links are said by (`paths_of_links`), each as a text says it (`BuildTexts::plain`) and as it is written: every step up of every text asks
    /// for them.
    link_paths: Vec<(String, String)>,
}

impl Shelf {
    /// Of the models folder at `root`, with what `more` says of the libraries elsewhere. What is hidden there — a bin of the deleted, the store's own files — is
    /// nobody's model, and a link is no other file: it is another word for one.
    pub(super) fn of(root: &Path, more: impl FnOnce(&mut Self)) -> Self {
        // absent-ok: a folder that is not there has no files.
        let real = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let mut shelf = Self { roots: vec![real.clone(), root.to_path_buf()], ..Self::default() };
        for (path, met) in Walker::files(&real) {
            let Some(rel) = Walker::relative(&path, &real).filter(|rel| !rel.is_empty()) else { continue };
            shelf.stand(&rel);
            let is_hidden = StorePath::clean(&rel).is_none();
            match met {
                Met::File if is_hidden => {}
                Met::File => shelf.named_so(&rel, |known| &mut known.files),
                Met::Closed => drop(shelf.folders.insert(BuildTexts::plain(&rel))),
                Met::Link => {
                    // One gone since the walk leads nowhere.
                    let Ok(words) = std::fs::read_link(&path) else { continue };
                    if !is_hidden {
                        shelf.named_so(&rel, |known| &mut known.links);
                    }
                    shelf.links.push(Link::of(&real, rel, words));
                }
            }
        }
        more(&mut shelf);
        shelf.settled()
    }

    /// The longest relative suffix that names a file or folder here, when a machine mounts the library elsewhere.
    pub(super) fn known_end<'path>(&self, path: &'path str) -> Option<&'path str> {
        BuildTexts::ends(path.trim_matches('/')).filter(|end| !end.is_empty() && self.knows(end)).last()
    }

    /// Whether something stands at `rel`: a file, a link, or a folder.
    pub(super) fn knows(&self, rel: &str) -> bool {
        let plain = BuildTexts::plain(rel);
        self.places.contains_key(&plain) || self.has_a_folder(&plain)
    }

    /// Something stands at `rel`.
    fn stand(&mut self, rel: &str) {
        *self.places.entry(BuildTexts::plain(rel)).or_default() += 1;
    }

    /// What stands at `rel` bears its name: a file, or a link.
    fn named_so(&mut self, rel: &str, among: impl FnOnce(&mut Namesakes) -> &mut BTreeSet<String>) {
        let rel = BuildTexts::plain(rel);
        among(self.named.entry(RelPath::name(&rel).to_string()).or_default()).insert(rel);
    }

    /// The file `rel` lies there too: a row of a library elsewhere. The row of a link to a file says no word of it, and a link is no other file there either
    /// (#787): beside one no name told the file itself.
    pub(super) fn add(&mut self, rel: &str) {
        self.stand(rel);
        let is_a_link = self.links.iter().any(|link| link.at == rel);
        self.named_so(rel, |known| if is_a_link { &mut known.links } else { &mut known.files });
    }

    /// The model's folder `rel` stands there too: a row of a library elsewhere. Its name is no file's.
    pub(super) fn add_folder(&mut self, rel: &str) {
        self.stand(rel);
        self.know_folder(rel);
    }

    /// A library elsewhere has a model's folder at `rel`, whatever its name ends in: a build that names it names no file, where none lies there (`is_a_file`).
    pub(super) fn know_folder(&mut self, rel: &str) {
        self.folders.insert(BuildTexts::plain(rel));
    }

    /// What lay at `rel` is gone, a file or a folder with all in it: a name it bore may tell the one file left. A part of a split model leaves the others, and
    /// they are one path. A link to it leads nowhere, and is no other file a text may mean (`has_another`).
    pub(super) fn forget(&mut self, rel: &str) {
        let mut gone = self.ways_here(rel);
        let rel = BuildTexts::plain(rel);
        if let Some(parts) = self.places.get_mut(&rel).filter(|parts| **parts > 1) {
            *parts -= 1;
            return;
        }
        gone.push(rel);
        for Namesakes { files, links } in self.named.values_mut() {
            files.retain(|path| !Self::lies_at(path, &gone));
            links.retain(|path| !Self::lies_at(path, &gone));
        }
        self.places.retain(|place, _| !Self::lies_at(place, &gone));
    }

    /// Whether `place` is one of `paths`, or lies in one.
    fn lies_at(place: &str, paths: &[String]) -> bool {
        paths.iter().any(|path| StorePath::lies_in(place, path))
    }

    /// The files at the top of the library, in no folder, one that lies there by a link too.
    pub(super) fn loose(&self) -> impl Iterator<Item = &String> {
        self.places.keys().filter(|rel| !rel.contains('/') && self.is_a_file(rel))
    }

    /// Whether the name of the file `rel` tells it: no other file bears that name.
    pub(super) fn is_told_by_name(&self, rel: &str) -> bool {
        let rel = BuildTexts::plain(rel);
        self.named.get(RelPath::name(&rel)).is_none_or(|known| known.files.iter().all(|path| *path == rel))
    }

    /// The names that tell the model in `folder` each by itself: no file elsewhere bears one, or, where links alone do, no link elsewhere.
    pub(super) fn names_told_in(&self, folder: &str) -> BTreeSet<&str> {
        let is_there = |name: &str| {
            let Namesakes { files, links } = self.named.get(name)?;
            Some(if files.is_empty() { links } else { files }.iter().all(|path| StorePath::lies_in(path, folder)))
        };
        self.within(folder).map(|place| RelPath::name(place)).filter(|name| is_there(name) == Some(true)).collect()
    }

    /// Every name a file or a folder bears here, as a text says it.
    pub(super) fn names(&self) -> BTreeSet<&str> {
        self.places.keys().chain(&self.folders).flat_map(|place| place.split('/')).collect()
    }

    /// The files and the links of the name `name`, as a text says it.
    pub(super) fn named(&self, name: &str) -> Vec<String> {
        let known = self.named.get(name).into_iter();
        known.flat_map(|Namesakes { files, links }| files.iter().chain(links)).cloned().collect()
    }

    /// Whether something that stays when `gone` goes lies at another path than `whole` of the same `end`, or in a folder of such a path: a text that says no
    /// more of a path than its end may mean that one.
    pub(super) fn has_another(&self, whole: &str, end: &str, gone: &[String]) -> bool {
        let ends_so =
            |path: &str| path != whole && path.strip_suffix(end).is_some_and(|before| before.is_empty() || before.ends_with('/'));
        let stays = |place: &&String| StorePath::clean(place).is_some() && !Self::lies_at(place, gone);
        self.places.keys().filter(stays).any(|place| BuildTexts::folders(place).chain([place.as_str()]).any(ends_so))
    }

    /// What the walk knows to lie in `folder`, at any depth.
    fn within(&self, folder: &str) -> impl Iterator<Item = &String> {
        let within = format!("{folder}/");
        self.places.range(within.clone()..).map(|(place, _)| place).take_while(move |place| place.starts_with(&within))
    }

    /// Whether a folder stands at `rel`, by its path as a text says it: one a row or a look names, or one something lies in.
    fn has_a_folder(&self, rel: &str) -> bool {
        self.folders.contains(rel) || self.within(rel).next().is_some()
    }

    /// Whether a file, and no link, stands at `rel`, by its path as a text says it.
    fn has_a_file(&self, rel: &str) -> bool {
        self.named.get(RelPath::name(rel)).is_some_and(|known| known.files.contains(rel))
    }

    /// Whether what a text says in `folder`, told by `is_said` of a path from there, may lie in it: right there, or in a folder in it of the same end, for the
    /// text says no more of the path than `end`. Where the walk knows nothing in it — it is of a library elsewhere, or lost, or a link is on its way — it may.
    pub(super) fn may_have(&self, folder: &str, end: &str, is_said: impl Fn(&str) -> bool) -> bool {
        let from_there =
            |place: &String| BuildTexts::ends(place).filter_map(|path| path.strip_prefix(end)?.strip_prefix('/')).any(&is_said);
        let mut here = self.within(folder).peekable();
        here.peek().is_none() || here.any(from_there)
    }

    /// Whether something else lies in the folder of the file `rel`, at any depth. What is hidden there is nobody's.
    pub(super) fn has_beside(&self, rel: &str) -> bool {
        let own = BuildTexts::plain(rel);
        let folder = RelPath::parent(&own);
        self.within(&folder).any(|place| *place != own && StorePath::clean(place).is_some())
    }
}

impl<'app> ModelGc<'app> {
    /// The view as it is asked of the files of a store of this `kind`: a name tells a file among those its own list counts (`Shelf::is_told_by_name`). The rows
    /// of a library count the names of every library and of the models folder, the list of the models folder its own alone. A rename and a move of the same
    /// file said the opposite of its row (#768).
    pub fn of_store(app: &'app App, kind: &str) -> Self {
        Self { app, of_library: kind == "library" }
    }

    /// What lies in the models folder, and what the last look at each library told of it: its links, its folders of models, and all its files where a file of a
    /// library is asked of.
    ///
    /// A link of a library leads whoever says it to the file at its path on this disk too (#787). Which of the two a build reads is told by the folders its
    /// machine has the libraries under, and nobody here knows them: the clean-up keeps the file.
    pub(super) fn shelf(&self) -> Shelf {
        self.shelf_but(|_, _| false)
    }

    /// The same as a rename is asked of. On this disk it changes nothing where a link leads from one place of a library elsewhere to another.
    pub(super) fn shelf_of_a_rename(&self) -> Shelf {
        self.shelf_but(|link, _| link.is_of_libraries_alone())
    }

    /// The same as a move out of the store at `root` is asked of (#793). It changes nothing where a link leads into another one.
    pub(super) fn shelf_of_a_move(&self, root: &Path) -> Shelf {
        // absent-ok: a store that is not there gives no file away.
        let real = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        self.shelf_but(|link, roots| link.leads_into(roots).is_some_and(|into| *into != real && into != root))
    }

    /// The same without the links that `is_no_matter` tells, by each and the folders of all the libraries.
    fn shelf_but(&self, is_no_matter: impl Fn(&Link, &[PathBuf]) -> bool) -> Shelf {
        let stores = StoreRegistry::of(self.app);
        Shelf::of(&self.app.models_dir(), |shelf| {
            shelf.add_links(stores.links(), !self.of_library);
            shelf.leave_out(is_no_matter);
            for (rel, is_folder) in stores.listed() {
                match (self.of_library, is_folder) {
                    (true, true) => shelf.add_folder(&rel),
                    (true, false) => shelf.add(&rel),
                    (false, true) => shelf.know_folder(&rel),
                    (false, false) => {}
                }
            }
        })
    }

    /// The same for the `rows` of the libraries, as a page is given them.
    pub(super) fn shelf_of_rows<'rows>(&self, rows: impl Iterator<Item = &'rows Value>) -> Shelf {
        Shelf::of(&self.app.models_dir(), |shelf| {
            shelf.add_links(StoreRegistry::of(self.app).links(), false);
            for file in rows {
                let rel = Coerce::text(file.get("path"));
                if Coerce::truthy(file.get("kind")) { shelf.add_folder(&rel) } else { shelf.add(&rel) }
            }
        })
    }
}
