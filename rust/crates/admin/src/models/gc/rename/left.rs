//! Whom a rename would leave without what they find now (`ModelGc::left_behind`). The paths a build's fields say follow the rename (`rename_references`); its
//! texts do not, nor a link of the library, nor the names its start looks for in a folder it takes whole. Such a build would not start, and what it needs
//! would be nobody's, for the clean-up to offer (#768). The rename is refused, and names the builds.

use super::super::texts::Sought;
use super::*;
use crate::domain::engine_ids::EngineIds;
use crate::models::walk::RelPath;

/// Why a build would not find after a rename what it finds now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Left {
    /// It says the path in a text, its own (#758) or its engine's start line (#762), or waits with the request its machine keeps (#768).
    OwnWords,
    /// It finds the model through a link of the library, and the link would lead nowhere (#768).
    ByLink,
    /// It takes a folder whole, and what it looks for in it would be under another name, or out of it (#768).
    WholeFolder,
}

impl Left {
    /// The word a page acts on, and the reason in words.
    pub fn said(self) -> (&'static str, &'static str) {
        match self {
            Self::OwnWords => {
                ("own-words", "a cell finds it by a text, its own or its engine's start line, and no rename writes into one")
            }
            Self::ByLink => ("by-link", "a cell finds it through a link of the library, and the link would lead nowhere"),
            Self::WholeFolder => {
                ("whole-folder", "a cell takes the whole folder it lies in, and would not find it there: rename the folder")
            }
        }
    }
}

/// The builds one rename would leave so, for one reason: the first there is.
#[derive(Debug, PartialEq, Eq)]
pub struct LeftBehind {
    pub why: Left,
    /// As "host:cell".
    pub cells: Vec<String>,
}

/// One rename, as each build is asked of it.
struct Rename<'said> {
    from: &'said str,
    to: &'said str,
    shelf: Shelf,
    /// What lies at `from`, as the texts are asked for it.
    sought: Vec<Sought>,
    /// Every path to it, itself first.
    ways: Vec<String>,
    /// The paths through links that would lead nowhere.
    torn: Vec<String>,
}

impl<'said> Rename<'said> {
    fn of(from: &'said str, to: &'said str, files: &[String], mut shelf: Shelf) -> Self {
        files.iter().for_each(|file| shelf.add(file));
        // A folder's files keep their names, and so does a file that only goes to another folder.
        let keeps_name = |path: &str| path != from || RelPath::name(from) == RelPath::name(to);
        let there = files.iter().map(String::as_str).filter(|file| StorePath::lies_in(file, from) && *file != from);
        let sought = [from].into_iter().chain(there).map(|path| Sought::of(path).keeping_its_name(keeps_name(path))).collect();
        Self { from, to, sought, ways: shelf.ways(from), torn: shelf.torn(from, to), shelf }
    }

    /// Whether what lies at `from` lies in `folder`, and is not all of it, by any path to it.
    fn is_of(&self, folder: &str) -> bool {
        self.ways.iter().any(|way| way != folder && StorePath::lies_in(way, folder))
    }
}

impl ModelGc<'_> {
    /// The cells a rename of `from` to `to` would leave without what they find now, once the paths their fields say have followed. `files`: what the asker
    /// knows to lie there or beside it, besides what the walk of the models folder and the rows of the libraries say.
    pub fn left_behind(&self, from: &str, to: &str, files: &[String]) -> Option<LeftBehind> {
        let (_, models_root) = self.launch();
        let rename = Rename::of(from, to, files, self.shelf_of_a_rename());
        let mut left: BTreeMap<Left, Vec<String>> = BTreeMap::new();
        // A copy, for the registry of the engines has locks of its own, and none is taken while the document is held.
        let doc = self.app.admin.read(Document::clone);
        for (id, slot) in Self::slots(&doc) {
            let mut after = Value::clone(&slot);
            // A rename writes into no request a machine keeps: a build that waits says its paths as before.
            if matches!(slot, Cow::Borrowed(_)) {
                self.follow_slot(&mut after, &models_root, from, to);
            }
            if let Some(why) = self.why_left(&doc, (&slot, &after), &models_root, &rename) {
                left.entry(why).or_default().push(Self::owner_of(id, &slot));
            }
        }
        left.pop_first().map(|(why, cells)| LeftBehind { why, cells })
    }

    /// Why the build in `slot`, which says its paths as in `after` once the rename is done, would be left behind; none where it finds all it needs.
    fn why_left(&self, doc: &Document, (slot, after): (&Value, &Value), models_root: &str, rename: &Rename<'_>) -> Option<Left> {
        let paths = |slot: &Value| {
            let settings = BuildFields::of_value(slot.get("config").unwrap_or(&Value::Null));
            let named = self.named_paths(slot, models_root).into_iter().map(|named| named.rel);
            named.chain(self.read_by_start(&settings)).collect::<Vec<_>>()
        };
        let said = paths(slot);
        let texts = self.texts(doc, after, &rename.shelf);
        let hold =
            |sought: &[Sought]| texts.as_ref().is_some_and(|texts| sought.iter().any(|path| texts.hold(path, &rename.shelf)));
        // Its copy elsewhere on the machine is told by the file's name (`Shelf::is_told_by_name`): under another one the file is nobody's.
        let loses_its_name = || {
            let is_renamed = RelPath::name(rename.from) != RelPath::name(rename.to) && rename.shelf.is_told_by_name(rename.from);
            let sought = Sought::of(rename.from);
            is_renamed && texts.as_ref().is_some_and(|texts| texts.say_its_name(&sought))
        };
        if paths(after).iter().any(|path| StorePath::lies_in(path, rename.from)) || hold(&rename.sought) || loses_its_name() {
            return Some(Left::OwnWords);
        }
        let torn: Vec<Sought> = rename.torn.iter().map(|way| Sought::of(way)).collect();
        if said.iter().any(|path| rename.torn.iter().any(|way| StorePath::lies_in(path, way))) || hold(&torn) {
            return Some(Left::ByLink);
        }
        let takes_a_folder = said.iter().any(|path| rename.is_of(path));
        (takes_a_folder || self.takes_from_beside(doc, slot, models_root, texts.as_ref(), rename)).then_some(Left::WholeFolder)
    }

    /// Whether the build in `slot` is one whose start nobody here reads (`OwnStart`), and would lose what lies beside its model: the model leaves it, or it goes
    /// from under the name the program looks for. The model itself follows in its field, and may have another name.
    fn takes_from_beside(
        &self,
        doc: &Document,
        slot: &Value,
        models_root: &str,
        texts: Option<&BuildTexts>,
        rename: &Rename<'_>,
    ) -> bool {
        if EngineIds::reads_are_known(doc, &self.app.runners, slot) {
            return false;
        }
        let shelf = &rename.shelf;
        let leaves = |model: &String| {
            let folder = RelPath::parent(model);
            if model == rename.from {
                folder != RelPath::parent(rename.to) && shelf.has_beside(model)
            } else {
                rename.is_of(&folder)
            }
        };
        let is_beside = |texts: &BuildTexts| {
            let links = rename.ways.iter().flat_map(|way| shelf.links_beside(way));
            rename.ways.iter().any(|way| texts.name_beside(&Sought::of(way), shelf))
                || links.into_iter().any(|link| texts.name_as_a_file(&Sought::of(&link), shelf))
        };
        let mut models = self.models_of(slot, models_root);
        models.extend(texts.into_iter().flat_map(|texts| texts.right_behind(shelf)));
        self.places_of_models(&models, shelf).iter().any(leaves) || texts.is_some_and(is_beside)
    }
}
