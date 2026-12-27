//! The links of the library, and those of the libraries elsewhere (#768, #787). A build may name its model through one: a path no walk goes, and the clean-up
//! asks of the one the file lies at.
//!
//! A link is read by its own words. Its target is not touched, for one on a disk that does not answer would hold up whoever asks.

use super::Shelf;
use crate::models::gc::texts::BuildTexts;
use crate::models::walk::{RelPath, Resolved, Walker};
use rules::StorePath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// A link of a library.
#[derive(Debug, Clone)]
pub(super) struct Link {
    /// Where it stands.
    pub(super) at: String,
    /// Its own words: a path from the folder it stands in, or from the machine's root.
    words: PathBuf,
    /// The folder of the library it stands in.
    root: PathBuf,
    /// Where they lead: to a place of a library by its path from there, or out of them all, by a path from the machine's root (`Shelf::settled`).
    to: String,
    /// It stands in a library elsewhere, and it is this disk that is asked of (`ModelGc::of_store`): nothing that goes from this disk takes it along.
    is_elsewhere: bool,
}

impl Link {
    /// The link at `at` in the library at `root`, by its own `words`.
    pub(super) fn of(root: &Path, at: String, words: PathBuf) -> Self {
        Self { at, words, root: root.to_path_buf(), to: String::new(), is_elsewhere: false }
    }

    /// Where its words lead from `at`, by a path from the machine's root.
    fn led(&self, at: &str) -> PathBuf {
        Resolved::by_words(&self.root.join(RelPath::parent(at)).join(&self.words))
    }

    /// The library its words lead into, the nearest of `roots`; none where they are another machine's, or lead out of them all.
    pub(super) fn leads_into<'known>(&self, roots: &'known [PathBuf]) -> Option<&'known PathBuf> {
        let led = self.led(&self.at);
        roots.iter().filter(|root| led.starts_with(root)).max_by_key(|root| root.components().count())
    }

    /// Whether it leads from one place of a library elsewhere to another place of it: what a rename on this disk changes nothing in.
    pub(super) fn is_of_libraries_alone(&self) -> bool {
        self.is_elsewhere && self.led(&self.at).starts_with(&self.root)
    }

    /// Where `place` is by it; none where the link stands at none of the folders around it, nor at the place itself.
    fn leads(&self, place: &str) -> Option<String> {
        let led = StorePath::moved(place, &self.at, &self.to)?;
        Some(if self.to.is_empty() { led.trim_start_matches('/').to_string() } else { led })
    }
}

/// The paths from a place to what lies there, each link on the way followed by its words.
struct Way {
    /// All of them, the place itself first.
    places: Vec<String>,
    /// Those where no link stands, of a library or out of them all, and those a library has a folder or a file of its own at (#787): two libraries may have links
    /// of their own at one path, or the one a link and the other a folder. A ring has none.
    ends: Vec<String>,
}

impl Shelf {
    /// The most ways one file is looked for by. No library has so many: they are rings, links to folders that hold them, and each more way by them is
    /// one more look into every text.
    const WAYS: usize = 256;
    /// As many links as a system follows to one file: more are a ring.
    const STEPS: usize = 40;

    /// The links of the libraries elsewhere, by the folder of each (`StoreRegistry::links`, #787). `is_elsewhere`: it is this disk that is asked of, and not a
    /// library.
    pub(super) fn add_links(&mut self, libraries: BTreeMap<String, Vec<(String, String)>>, is_elsewhere: bool) {
        for (root, links) in libraries {
            let root = PathBuf::from(root);
            self.links.extend(links.into_iter().map(|(at, words)| Link { is_elsewhere, ..Link::of(&root, at, words.into()) }));
            self.roots.push(root);
        }
    }

    /// Without the links `is_no_matter` tells, by the link and the folders of all the libraries.
    pub(super) fn leave_out(&mut self, is_no_matter: impl Fn(&Link, &[PathBuf]) -> bool) {
        let Self { links, roots, .. } = self;
        links.retain(|link| !is_no_matter(link, roots));
    }

    /// With every link led to where it leads. It is asked once every library said what it has: a link may lead from one into another.
    pub(super) fn settled(mut self) -> Self {
        let led: Vec<String> = self.links.iter().map(|link| self.led_to(link, &link.at)).collect();
        self.links.iter_mut().zip(led).for_each(|(link, to)| link.to = to);
        self.know_by_ends();
        self.link_paths = self.paths_of_links();
        self
    }

    /// Where `link` would lead from `at`: to a place of a library by its path from there, or out of them all.
    fn led_to(&self, link: &Link, at: &str) -> String {
        let to = link.led(at);
        // A library may lie in a folder of another place that is known: the nearest one is its own.
        let within = self.roots.iter().filter_map(|root| Walker::relative(&to, root)).min_by_key(String::len);
        within.unwrap_or_else(|| to.to_string_lossy().into_owned())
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

    /// Every path a link is said by: its own, and those through a link that leads to a folder around it, `pine/x` for `maker/x` where `pine` leads to `maker`.
    fn paths_of_links(&self) -> Vec<(String, String)> {
        // Few lie in a folder a link leads to, and the ways to one are a look at every link.
        let led: BTreeSet<&str> = self.links.iter().map(|link| link.to.as_str()).collect();
        let is_in_one = |link: &&Link| BuildTexts::folders(&link.at).chain([""]).any(|folder| led.contains(folder));
        let through = self.links.iter().filter(is_in_one).flat_map(|link| self.ways(&link.at).into_iter().skip(1));
        let paths = self.links.iter().map(|link| link.at.clone()).chain(through).map(|at| (BuildTexts::plain(&at), at));
        // Two libraries may have a link at one path.
        paths.collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// What is said once a step up is taken from where `said`, the words before it, ends: from a link of a library, it leads to the folder above each place the
    /// link leads to. Nothing where no link is said there, or it leads out of the libraries, or nowhere.
    pub(in crate::models::gc) fn above(&self, said: &str) -> BTreeSet<String> {
        let roots = self.link_paths.iter().filter_map(|(path, at)| Some((said.strip_suffix(path.as_str())?.len(), at)));
        let stands: Vec<_> = roots.filter(|(root, _)| BuildTexts::begins_after(said.split_at(*root).0)).collect();
        // The longest path said there is the link's own: one of a folder's name alone may stand at the end of it.
        let Some(root) = stands.iter().map(|(root, _)| *root).min() else { return BTreeSet::new() };
        let before = said.split_at(root).0;
        let folders = stands.iter().filter(|(at, _)| *at == root).flat_map(|(_, at)| self.above_ends(at));
        folders.map(|above| format!("{before}{above}").trim_end_matches('/').to_string()).collect()
    }

    /// The same where the link is said by no more than an end of its path (#787), `clay/far` for `oak/clay/far`: what is said before that end, and the folder by its
    /// own path from the library's root. `may_be_in` tells of what is said before the end whether the path may go on there from the folder the link's end lies in.
    pub(in crate::models::gc) fn above_by_an_end<'said>(
        &self,
        said: &'said str,
        may_be_in: impl Fn(&str, &str) -> bool,
    ) -> BTreeSet<(&'said str, String)> {
        let mut out = BTreeSet::new();
        for (path, at) in &self.link_paths {
            for folder in BuildTexts::folders(path) {
                let before = path.strip_prefix(folder).and_then(|end| said.strip_suffix(end.trim_start_matches('/')));
                let Some(before) = before.filter(|before| may_be_in(before, folder)) else { continue };
                out.extend(self.above_ends(at).map(|above| (before, above)));
            }
        }
        out
    }

    /// The folder above each place of a library the link at `at` leads to.
    fn above_ends(&self, at: &str) -> impl Iterator<Item = String> {
        self.way(at).ends.into_iter().filter(|to| !to.starts_with('/')).map(|to| Self::over(&to))
    }

    /// The folder `place` lies in, by its path from the library's root.
    fn over(place: &str) -> String {
        // absent-ok: above a folder at the library's top is the library itself.
        place.rsplit_once('/').map_or_else(String::new, |(above, _)| above.to_string())
    }

    fn way(&self, rel: &str) -> Way {
        let mut way = Way { places: vec![rel.to_string()], ends: Vec::new() };
        let mut at = 0;
        while let Some(here) = way.places.get(at).filter(|_| at < Self::STEPS).cloned() {
            let led: Vec<String> = self.links.iter().filter_map(|link| link.leads(&here)).collect();
            if led.is_empty() || self.has_its_own(&here) {
                way.ends.push(here);
            }
            for to in led {
                if !way.places.contains(&to) {
                    way.places.push(to);
                }
            }
            at += 1;
        }
        way
    }

    /// Whether a library has a folder or a file of its own at `place`, by whatever link another one gets there.
    fn has_its_own(&self, place: &str) -> bool {
        let place = BuildTexts::plain(place);
        self.has_a_file(&place) || self.has_a_folder(&place)
    }

    /// The paths from `rel` to what lies there, each link on the way followed by its words: `rel` first, and at each end a place where no link stands, of a
    /// library or out of them all.
    pub(in crate::models::gc) fn followed(&self, rel: &str) -> Vec<String> {
        self.way(rel).places
    }

    /// Whether a file lies at `rel`, and no folder. The walk tells it, and the disk is not asked: a link on the way may lead to one that does not answer. What
    /// the walk does not know lies in a library elsewhere, out of this one behind a link, or nowhere. A name tells it then, its own or one a link says.
    ///
    /// A file stays one where another library has a folder at its path, a model's or one with files in it: the build may read the file, and what lies beside it.
    pub(in crate::models::gc) fn is_a_file(&self, rel: &str) -> bool {
        let Way { places, ends } = self.way(rel);
        let is_called_so = || places.iter().any(|at| RelPath::ends_as_a_file(RelPath::name(at)));
        let known = |at: &String| {
            let at = BuildTexts::plain(at);
            let is_a_folder = !self.has_a_file(&at) && self.has_a_folder(&at);
            (is_a_folder || self.places.contains_key(&at)).then_some(!is_a_folder)
        };
        if ends.is_empty() { is_called_so() } else { ends.iter().any(|end| known(end).unwrap_or_else(is_called_so)) }
    }

    /// The links that lead to a file in a folder around `rel`, by every path to each: a program that is handed one may follow it first, and look beside the
    /// file (`OwnStart`).
    pub(in crate::models::gc) fn links_beside(&self, rel: &str) -> Vec<String> {
        let is_around = |folder: &str| StorePath::lies_in(rel, folder);
        let is_beside = |to: &str| to.rsplit_once('/').is_some_and(|(folder, _)| is_around(folder)) && self.is_a_file(to);
        self.links.iter().filter(|link| is_beside(&link.to)).flat_map(|link| self.ways(&link.at)).collect()
    }

    /// Every path that is lost with `rel`: itself, those through the links that lead to it or to a folder around it, and the links that lead to
    /// something in it. A way goes by each link once, and one that lies in another is that one: whoever asks of a folder asks of all in it.
    pub(in crate::models::gc) fn ways(&self, rel: &str) -> Vec<String> {
        self.ways_by(rel, |_| true)
    }

    /// The same by the links that stand where it is asked of: on this disk they alone go with a file of it, or lead nowhere once it is gone. Another file of this
    /// disk may lie at the path of a link of a library elsewhere, and it stays (#787).
    pub(in crate::models::gc) fn ways_here(&self, rel: &str) -> Vec<String> {
        self.ways_by(rel, |link| !link.is_elsewhere)
    }

    fn ways_by(&self, rel: &str, is_one: impl Fn(&Link) -> bool) -> Vec<String> {
        let mut ways: Vec<(String, Vec<&str>)> = vec![(rel.to_string(), Vec::new())];
        let mut at = 0;
        while let Some((way, by)) = ways.get(at).cloned() {
            for Link { at: link, to, .. } in self.links.iter().filter(|link| is_one(link)) {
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
    pub(in crate::models::gc) fn torn(&self, from: &str, to: &str) -> Vec<String> {
        let there = |path: &str| StorePath::moved(path, from, to);
        let is_torn = |link: &&Link| match (there(&link.at), there(&link.to)) {
            (None, _) => false,
            (Some(_), led) if link.words.is_absolute() => led.is_some(),
            (Some(at), led) => self.led_to(link, &at) != led.unwrap_or_else(|| link.to.clone()),
        };
        let gone_with_it = self.links.iter().filter(is_torn).flat_map(|link| self.ways(&link.at));
        self.ways(from).into_iter().skip(1).chain(gone_with_it).collect()
    }
}
