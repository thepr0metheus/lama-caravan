//! What lies in the models folder, out of one walk, for what the words of a build alone do not say (#768): whether the name of a file tells it from
//! every other one, and by which other paths a file is reached.
//!
//! A start may read a copy of a library's file elsewhere on its machine, and its words say that place: a table that lies beside no model, copied to
//! a home folder. Nothing of such a path is the library's but the file's name. Where one file bears it, that is the file the copy was made of; of two,
//! nobody here can say which.
//!
//! A library may hold links, and a build reads a model through one: it names a path no walk goes, and the clean-up asks of the one the file lies at.
//! The links of a library on another disk are not known here: its rows say no word of them.

use super::texts::BuildTexts;
use crate::models::walk::{RelPath, Resolved, Walker};
use rules::StorePath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The files of the library by their names, and its links.
#[derive(Debug, Default, Clone)]
pub(super) struct Shelf {
    /// Every path of the library that is no folder, a link and a hidden one too, as a text says it (`BuildTexts::plain`), and how many files the walk met
    /// there, less the parts that went since: the parts of a split model are one path.
    places: BTreeMap<String, usize>,
    /// The paths each name stands at. Every part of a split model is one name and one path (`BuildTexts::plain`).
    named: BTreeMap<String, BTreeSet<String>>,
    /// Each link: where it stands, and where its own words lead, to a place of the library by its path from there or out of it, by a path from the machine's
    /// root.
    links: Vec<(String, String)>,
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
        let mut shelf = Self::default();
        // absent-ok: a folder that is not there has no files.
        let real = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        for (path, is_link) in Walker::files(&real) {
            let Some(rel) = Walker::relative(&path, &real) else { continue };
            if !is_link && StorePath::clean(&rel).is_some() {
                shelf.add(&rel);
                continue;
            }
            *shelf.places.entry(BuildTexts::plain(&rel)).or_default() += 1;
            shelf.links.extend(is_link.then(|| Self::led_to(&path, [&real, root])).flatten().map(|to| (rel, to)));
        }
        shelf
    }

    /// Where the link at `path` leads (`links`); none where it is gone since the walk. By the link's own words: its target is not touched, for one on a disk
    /// that does not answer would hold up whoever asks.
    fn led_to(path: &Path, roots: [&Path; 2]) -> Option<String> {
        let to = Resolved::by_words(&path.parent()?.join(std::fs::read_link(path).ok()?));
        let within = roots.into_iter().find_map(|root| Walker::relative(&to, root));
        Some(within.unwrap_or_else(|| to.to_string_lossy().into_owned()))
    }

    /// The file `rel` lies there too: a row of a library elsewhere.
    pub(super) fn add(&mut self, rel: &str) {
        let rel = BuildTexts::plain(rel);
        *self.places.entry(rel.clone()).or_default() += 1;
        self.named.entry(RelPath::name(&rel).to_string()).or_default().insert(rel);
    }

    /// What lay at `rel` is gone, a file or a folder with all in it: a name it bore may tell the one file left. A part of a split model leaves the others, and
    /// they are one path. Its place stays, and so do the links to it: a build that says one of them needed the file, and went with it.
    pub(super) fn forget(&mut self, rel: &str) {
        let rel = BuildTexts::plain(rel);
        match self.places.get_mut(&rel) {
            Some(parts) if *parts > 1 => *parts -= 1,
            _ => self.named.values_mut().for_each(|paths| paths.retain(|path| !StorePath::lies_in(path, &rel))),
        }
    }

    /// The files at the top of the library, in no folder, one that lies there by a link too.
    pub(super) fn loose(&self) -> impl Iterator<Item = &String> {
        self.places.keys().filter(|rel| !rel.contains('/') && self.is_a_file(rel))
    }

    /// Whether the name of the file `rel` tells it: no other file bears that name.
    pub(super) fn is_told_by_name(&self, rel: &str) -> bool {
        let rel = BuildTexts::plain(rel);
        self.named.get(RelPath::name(&rel)).is_none_or(|paths| paths.iter().all(|path| *path == rel))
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
            self.links.iter().find_map(|(link, to)| {
                let led = StorePath::moved(at, link, to)?;
                Some(if to.is_empty() { led.trim_start_matches('/').to_string() } else { led })
            })
        };
        std::iter::successors(Some(rel.to_string()), next).take(Self::STEPS).collect()
    }

    /// Whether a file lies at `rel`, and no folder. The walk tells it, and the disk is not asked: a link on the way may lead to one that does not answer. What
    /// the walk does not know lies in a library elsewhere, out of this one behind a link, or nowhere. A name tells it then, its own or one a link says.
    pub(super) fn is_a_file(&self, rel: &str) -> bool {
        let way = self.followed(rel);
        let end = way.last().filter(|_| way.len() < Self::STEPS).map(|at| BuildTexts::plain(at));
        let known = end.and_then(|at| {
            let is_a_folder = self.within(&at).next().is_some();
            (is_a_folder || self.places.contains_key(&at)).then_some(!is_a_folder)
        });
        known.unwrap_or_else(|| way.iter().any(|at| RelPath::ends_as_a_file(RelPath::name(at))))
    }

    /// The links that lead to a file in a folder around `rel`, by every path to each: a program that is handed one may follow it first, and look beside the
    /// file (`OwnStart`).
    pub(super) fn links_beside(&self, rel: &str) -> Vec<String> {
        let is_around = |folder: &str| StorePath::lies_in(rel, folder);
        let is_beside = |to: &str| to.rsplit_once('/').is_some_and(|(folder, _)| is_around(folder)) && self.is_a_file(to);
        self.links.iter().filter(|(_, to)| is_beside(to)).flat_map(|(link, _)| self.ways(link)).collect()
    }

    /// Every path that is lost with `rel`: itself, those through the links that lead to it or to a folder around it, and the links that lead to
    /// something in it. A way goes by each link once, and one that lies in another is that one: whoever asks of a folder asks of all in it.
    pub(super) fn ways(&self, rel: &str) -> Vec<String> {
        let mut ways: Vec<(String, Vec<&str>)> = vec![(rel.to_string(), Vec::new())];
        let mut at = 0;
        while let Some((way, by)) = ways.get(at).cloned() {
            for (link, to) in &self.links {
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
}
