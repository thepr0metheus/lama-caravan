//! What lies in the models folder, out of one walk, for what the words of a build alone do not say (#768): whether the name of a file tells it from
//! every other one, and by which other paths a file is reached.
//!
//! A start may read a copy of a library's file elsewhere on its machine, and its words say that place: a table that lies beside no model, copied to
//! a home folder. Nothing of such a path is the library's but the file's name. Where one file bears it, that is the file the copy was made of; of two,
//! nobody here can say which.
//!
//! A library may hold links, and a build reads a model through one: it names a path no walk goes, and the clean-up asks of the one the file lies at.
//! The links of a library on another disk are not known here: its rows say no word of them.

use super::ModelGc;
use super::texts::BuildTexts;
use crate::app::App;
use crate::models::stores::StoreRegistry;
use crate::models::walk::{Met, RelPath, Resolved, Walker};
use rules::StorePath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// A link of the library.
#[derive(Debug, Clone)]
struct Link {
    /// Where it stands.
    at: String,
    /// Its own words: a path from the folder it stands in, or from the machine's root.
    words: PathBuf,
    /// Where they lead: to a place of the library by its path from there, or out of it, by a path from the machine's root.
    to: String,
}

/// Every path of the library that ends in one name, of a file and of a link apart: a link is no other file.
#[derive(Debug, Default, Clone)]
struct Namesakes {
    files: BTreeSet<String>,
    links: BTreeSet<String>,
}

/// The files of the library by their names, and its links.
#[derive(Debug, Default, Clone)]
pub(super) struct Shelf {
    /// The folder of the library, by its real path and by the one the settings say: a link says a place of it by either.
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
    /// The most ways one file is looked for by. No library has so many: they are rings, links to folders that hold them, and each more way by them is
    /// one more look into every text.
    const WAYS: usize = 256;
    /// As many links as a system follows to one file: more are a ring.
    const STEPS: usize = 40;

    /// Of the models folder at `root`. What is hidden there — a bin of the deleted, the store's own files — is nobody's model, and a link is no other
    /// file: it is another word for one.
    pub(super) fn of(root: &Path) -> Self {
        // absent-ok: a folder that is not there has no files.
        let real = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let mut shelf = Self { roots: vec![real.clone(), root.to_path_buf()], ..Self::default() };
        for (path, met) in Walker::files(&real) {
            let Some(rel) = Walker::relative(&path, &real).filter(|rel| !rel.is_empty()) else { continue };
            if met == Met::File && StorePath::clean(&rel).is_some() {
                shelf.add(&rel);
                continue;
            }
            shelf.stand(&rel);
            match met {
                Met::File => {}
                Met::Closed => drop(shelf.folders.insert(BuildTexts::plain(&rel))),
                // One gone since the walk leads nowhere.
                Met::Link => shelf.links.extend(std::fs::read_link(&path).ok().map(|words| {
                    let to = Self::led_to(&shelf.roots, &rel, &words);
                    Link { at: rel, words, to }
                })),
            }
        }
        for Link { at, .. } in shelf.links.iter().filter(|link| StorePath::clean(&link.at).is_some()) {
            let said = BuildTexts::plain(at);
            shelf.named.entry(RelPath::name(&said).to_string()).or_default().links.insert(said);
        }
        shelf.know_by_ends();
        shelf.link_paths = shelf.paths_of_links();
        shelf
    }

    /// The links that lead out of the library by the words of another machine, `/mnt/models/M/x.gguf`, where this controller keeps the library under a folder of
    /// its own (#768): the file was nobody's. Each leads to the longest end of its path that something else lies at here. One that says a file of the same end
    /// on another disk keeps that file for nothing: the two are not told apart here.
    fn know_by_ends(&mut self) {
        let known = |link: &Link| {
            let out = link.to.strip_prefix('/').filter(|_| link.words.is_absolute())?;
            let own = BuildTexts::plain(&link.at);
            let ends = BuildTexts::ends(out).collect::<Vec<_>>().into_iter().rev();
            ends.map(str::to_string).find(|end| {
                let end = BuildTexts::plain(end);
                end != own && (self.places.contains_key(&end) || self.within(&end).next().is_some())
            })
        };
        let led: Vec<Option<String>> = self.links.iter().map(known).collect();
        for (link, to) in self.links.iter_mut().zip(led) {
            link.to = to.unwrap_or_else(|| std::mem::take(&mut link.to));
        }
    }

    /// The longest relative suffix that names a file or folder here, when a machine mounts the library elsewhere.
    pub(super) fn known_end<'path>(&self, path: &'path str) -> Option<&'path str> {
        BuildTexts::ends(path.trim_matches('/'))
            .filter(|end| !end.is_empty())
            .filter(|end| {
                let plain = BuildTexts::plain(end);
                self.places.contains_key(&plain) || self.folders.contains(&plain) || self.within(&plain).next().is_some()
            })
            .last()
    }

    /// Every path a link is said by: its own, and those through a link that leads to a folder around it, `pine/x` for `maker/x` where `pine` leads to `maker`.
    fn paths_of_links(&self) -> Vec<(String, String)> {
        // Few lie in a folder a link leads to, and the ways to one are a look at every link.
        let led: BTreeSet<&str> = self.links.iter().map(|link| link.to.as_str()).collect();
        let is_in_one = |link: &&Link| BuildTexts::folders(&link.at).chain([""]).any(|folder| led.contains(folder));
        let through = self.links.iter().filter(is_in_one).flat_map(|link| self.ways(&link.at).into_iter().skip(1));
        self.links.iter().map(|link| link.at.clone()).chain(through).map(|at| (BuildTexts::plain(&at), at)).collect()
    }

    /// Where the link at `at` leads by its own `words`. Its target is not touched, for one on a disk that does not answer would hold up whoever asks.
    fn led_to(roots: &[PathBuf], at: &str, words: &Path) -> String {
        // absent-ok: a shelf nobody walked has no links.
        let stands = roots.first().cloned().unwrap_or_default().join(RelPath::parent(at));
        let to = Resolved::by_words(&stands.join(words));
        let within = roots.iter().find_map(|root| Walker::relative(&to, root));
        within.unwrap_or_else(|| to.to_string_lossy().into_owned())
    }

    /// Something stands at `rel`.
    fn stand(&mut self, rel: &str) {
        *self.places.entry(BuildTexts::plain(rel)).or_default() += 1;
    }

    /// The file `rel` lies there too: a row of a library elsewhere.
    pub(super) fn add(&mut self, rel: &str) {
        self.stand(rel);
        let rel = BuildTexts::plain(rel);
        self.named.entry(RelPath::name(&rel).to_string()).or_default().files.insert(rel);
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
        let mut gone = self.ways(rel);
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

    /// The files and the links of the name `name`, as a text says it.
    pub(super) fn named(&self, name: &str) -> Vec<String> {
        let known = self.named.get(name).into_iter();
        known.flat_map(|Namesakes { files, links }| files.iter().chain(links)).cloned().collect()
    }

    /// The folder a step up leads to from where `said`, the words before it, ends: from a link of the library, the one above the place it leads to. None where no
    /// link is said there, or it leads out of the library, or nowhere.
    pub(super) fn above(&self, said: &str) -> Option<String> {
        let roots = self.link_paths.iter().filter_map(|(path, at)| Some((said.strip_suffix(path.as_str())?.len(), at)));
        let stands = roots.filter(|(root, _)| BuildTexts::begins_after(said.split_at(*root).0));
        // The longest path said there is the link's own: one of a folder's name alone may stand at the end of it.
        let (root, at) = stands.min_by_key(|(root, _)| *root)?;
        let way = self.followed(at);
        let to = way.last().filter(|to| way.len() < Self::STEPS && !to.starts_with('/'))?;
        // absent-ok: above a folder at the library's top is the library itself.
        let above = to.rsplit_once('/').map_or("", |(above, _)| above);
        Some(format!("{}{above}", said.split_at(root).0).trim_end_matches('/').to_string())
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

    /// Whether what a text says in `folder`, told by `is_said` of a path from there, may lie in it: right there, or in a folder in it of the same end, for the
    /// text says no more of the path than `end`. Where the walk knows nothing in it — it is of a library elsewhere, or lost, or a link is on its way — it may.
    pub(super) fn may_have(&self, folder: &str, end: &str, is_said: impl Fn(&str) -> bool) -> bool {
        let from_there =
            |place: &String| BuildTexts::ends(place).filter_map(|path| path.strip_prefix(end)?.strip_prefix('/')).any(&is_said);
        let mut here = self.within(folder).peekable();
        here.peek().is_none() || here.any(from_there)
    }

    /// The paths from `rel` to what lies there, each link on the way followed by its words: `rel` first, and at the end a place where no link stands, of the
    /// library or out of it. A ring has no end.
    pub(super) fn followed(&self, rel: &str) -> Vec<String> {
        let next = |at: &String| {
            self.links.iter().find_map(|link| {
                let led = StorePath::moved(at, &link.at, &link.to)?;
                Some(if link.to.is_empty() { led.trim_start_matches('/').to_string() } else { led })
            })
        };
        std::iter::successors(Some(rel.to_string()), next).take(Self::STEPS).collect()
    }

    /// Whether a file lies at `rel`, and no folder. The walk tells it, and the disk is not asked: a link on the way may lead to one that does not answer. What
    /// the walk does not know lies in a library elsewhere, out of this one behind a link, or nowhere. A name tells it then, its own or one a link says.
    ///
    /// A file stays one where another library has a folder at its path, a model's or one with files in it: the build may read the file, and what lies beside it.
    pub(super) fn is_a_file(&self, rel: &str) -> bool {
        let way = self.followed(rel);
        let end = way.last().filter(|_| way.len() < Self::STEPS).map(|at| BuildTexts::plain(at));
        let known = end.and_then(|at| {
            let lies_there = self.named.get(RelPath::name(&at)).is_some_and(|known| known.files.contains(&at));
            let is_a_folder = !lies_there && (self.folders.contains(&at) || self.within(&at).next().is_some());
            (is_a_folder || self.places.contains_key(&at)).then_some(!is_a_folder)
        });
        known.unwrap_or_else(|| way.iter().any(|at| RelPath::ends_as_a_file(RelPath::name(at))))
    }

    /// The links that lead to a file in a folder around `rel`, by every path to each: a program that is handed one may follow it first, and look beside the
    /// file (`OwnStart`).
    pub(super) fn links_beside(&self, rel: &str) -> Vec<String> {
        let is_around = |folder: &str| StorePath::lies_in(rel, folder);
        let is_beside = |to: &str| to.rsplit_once('/').is_some_and(|(folder, _)| is_around(folder)) && self.is_a_file(to);
        self.links.iter().filter(|link| is_beside(&link.to)).flat_map(|link| self.ways(&link.at)).collect()
    }

    /// Whether something else lies in the folder of the file `rel`, at any depth. What is hidden there is nobody's.
    pub(super) fn has_beside(&self, rel: &str) -> bool {
        let own = BuildTexts::plain(rel);
        let folder = RelPath::parent(&own);
        self.within(&folder).any(|place| *place != own && StorePath::clean(place).is_some())
    }

    /// Every path that is lost with `rel`: itself, those through the links that lead to it or to a folder around it, and the links that lead to
    /// something in it. A way goes by each link once, and one that lies in another is that one: whoever asks of a folder asks of all in it.
    pub(super) fn ways(&self, rel: &str) -> Vec<String> {
        let mut ways: Vec<(String, Vec<&str>)> = vec![(rel.to_string(), Vec::new())];
        let mut at = 0;
        while let Some((way, by)) = ways.get(at).cloned() {
            for Link { at: link, to, .. } in &self.links {
                let through = if to.is_empty() { Some(format!("{link}/{way}")) } else { StorePath::moved(&way, to, link) };
                let through = through.or_else(|| StorePath::lies_in(to, &way).then(|| link.clone()));
                let is_new = |path: &String| ways.iter().all(|(known, _)| !StorePath::lies_in(path, known));
                let new = through.filter(|path| !by.contains(&link.as_str()) && is_new(path));
                if let Some(path) = new.filter(|_| ways.len() < Self::WAYS) {
                    ways.push((path, by.iter().copied().chain([link.as_str()]).collect()));
                }
            }
            at += 1;
        }
        ways.into_iter().map(|(way, _)| way).collect()
    }

    /// The paths a build may say through a link and finds nothing by once `from` became `to` (#768): the other ways to what lies there, and those through a link
    /// that goes with it. The words of a link stay as they are: one that counts the folders above `from` leads elsewhere from `to`, and one that says a path from
    /// the root leads where it did, so it is torn when that place itself goes.
    pub(super) fn torn(&self, from: &str, to: &str) -> Vec<String> {
        let there = |path: &str| StorePath::moved(path, from, to);
        let is_torn = |link: &&Link| match (there(&link.at), there(&link.to)) {
            (None, _) => false,
            (Some(_), led) if link.words.is_absolute() => led.is_some(),
            (Some(at), led) => Self::led_to(&self.roots, &at, &link.words) != led.unwrap_or_else(|| link.to.clone()),
        };
        let gone_with_it = self.links.iter().filter(is_torn).flat_map(|link| self.ways(&link.at));
        self.ways(from).into_iter().skip(1).chain(gone_with_it).collect()
    }
}

impl<'app> ModelGc<'app> {
    /// The view as it is asked of the files of a store of this `kind`: a name tells a file among those its own list counts (`Shelf::is_told_by_name`). The rows
    /// of a library count the names of every library and of the models folder, the list of the models folder its own alone. A rename and a move of the same
    /// file said the opposite of its row (#768).
    pub fn of_store(app: &'app App, kind: &str) -> Self {
        Self { app, of_library: kind == "library" }
    }

    /// What lies in the models folder, and what the last look at each library told of it: its folders of models, and all its files where a file of a library is
    /// asked of.
    pub(super) fn shelf(&self) -> Shelf {
        let mut shelf = Shelf::of(&self.app.models_dir());
        for (rel, is_folder) in StoreRegistry::of(self.app).listed() {
            match (self.of_library, is_folder) {
                (true, true) => shelf.add_folder(&rel),
                (true, false) => shelf.add(&rel),
                (false, true) => shelf.know_folder(&rel),
                (false, false) => {}
            }
        }
        shelf
    }
}
