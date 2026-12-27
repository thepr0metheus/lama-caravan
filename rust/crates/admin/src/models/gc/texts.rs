//! The files a build names in a text, and not in a field that holds a path of the library (#758): its own words, the command of a build that
//! is one with its variables and its folder, the values of its aliases and the words of their commands, its engine ID's own line, and a field
//! that says a file from the root of its machine, as the scout takes one. The clean-up read the library's paths in the fields alone, and
//! offered to delete the file of a build that names it in its own words. The same texts tell who needs the folder of an engine's version (#760).
//!
//! A machine reads the library under another folder than this controller does, and may read its own copy of a file on its fast disk. So a file
//! is looked for in a text by its path inside the library, whatever folder is said before it. Where a text leaves the place open — a file
//! named without its folder, a folder a variable fills in — it names every file it may be: a mark too many keeps a file, one too few deletes
//! a live one.
//!
//! No rename writes into a text: which folder of which machine a path in it means is not known here. A rename that would leave a build with
//! the old path in a text is refused, and says the build (`ModelGc::left_behind`).

use super::*;
use crate::domain::aliases::ServiceFields;
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::EngineIds;
use crate::domain::weight_endings::WeightEndings;
use crate::models::safetensors_header::SafetensorsHeader;
use crate::models::walk::RelPath;
use std::borrow::Cow;

mod sought;
pub(super) use sought::{Rest, Sought};

mod spot;
use spot::Spot;

/// The steps up of a text, taken.
mod steps;

/// What a shell fills in, as far as the texts or the library say it.
mod filled;

mod unsaid;
use unsaid::Unsaid;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The texts of one build, as a file is looked for in them.
#[derive(Debug)]
pub(crate) struct BuildTexts {
    /// All of them, each on its own line, as `plain` writes a path; nothing where one of them is `unread`.
    said: String,
    /// What they say behind a folder nobody says: `..`, a variable, a pattern.
    unsaid: Unsaid,
    /// One goes to work in a folder it says, by a `cd` or by the build's own field for it.
    goes: bool,
    /// One says more steps up than are taken in a text (`STEPS`): it may name any file.
    unread: bool,
    /// What a file is known by when no folder is said before its name: any other word of a text may be a folder's name.
    formats: WeightFormats,
}

/// Where a text of a start is typed: what a person opens to take a path out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextPlace<'doc> {
    /// A field of the build, by the name its form writes. `kept`: whether a build on its engine ID keeps the field beside its values (`ServiceFields`); the
    /// form shows no other. Where builds start from their fields it is so of every field.
    Field { name: &'doc str, kept: bool },
    /// The value the build gives an alias, by the alias's name.
    Value(&'doc str),
    /// The command of an alias on the engine ID, by the alias's name.
    Command(&'doc str),
    /// The start line of the engine ID: it has one.
    Line,
}

impl<'doc> TextPlace<'doc> {
    /// The place as a page says it in its own words: `{kind, name}`, no name for the start line, and `kept` of a field.
    pub(crate) fn json(self) -> Value {
        match self {
            Self::Field { name, kept } => json!({"kind": "field", "name": name, "kept": kept}),
            Self::Value(name) => json!({"kind": "value", "name": name}),
            Self::Command(name) => json!({"kind": "command", "name": name}),
            Self::Line => json!({"kind": "line", "name": null}),
        }
    }

    /// What it is called.
    pub(crate) fn name(self) -> Option<&'doc str> {
        match self {
            Self::Field { name, .. } | Self::Value(name) | Self::Command(name) => Some(name),
            Self::Line => None,
        }
    }
}

/// The texts a start of one build takes words from, by where they are said (`ModelGc::said`).
pub(crate) struct StartTexts<'doc> {
    /// In the build itself: what an operator types in it, the values of its aliases, and a field its engine reads a file or a model by where it says the
    /// path from the root of the machine or from a home folder, as a scout takes one (`ModelFetcher::without_copy`).
    own: Vec<(TextPlace<'doc>, &'doc str)>,
    /// Every other field of the build that says such a path: a chat template, a certificate. Its engine reads no model by them, so the clean-up asks
    /// none.
    beside: Vec<(TextPlace<'doc>, &'doc str)>,
    /// On the engine ID it starts on: the words of its aliases' commands there, and the ID's own line.
    on_id: Vec<(TextPlace<'doc>, Cow<'doc, str>)>,
    /// The words of those commands on every other engine ID: this start says none of them, and the next one may, once the build is put there.
    elsewhere: Vec<&'doc str>,
    formats: WeightFormats,
}

impl<'doc> StartTexts<'doc> {
    /// What the build itself says; none where none of it can name a file.
    pub(crate) fn own(&self) -> Option<BuildTexts> {
        BuildTexts::of(self.own.iter().chain(&self.beside).map(|(_, text)| *text), self.formats.clone(), None)
    }

    /// The same text by text, each with the place it is typed in; without those that can name no file.
    pub(crate) fn own_by_place(&self) -> Vec<(TextPlace<'doc>, BuildTexts)> {
        self.by_place(self.own.iter().chain(&self.beside).copied())
    }

    /// What is said on the engine ID it starts on; none where none of it can name a file.
    pub(crate) fn on_id(&self) -> Option<BuildTexts> {
        BuildTexts::of(self.on_id.iter().map(|(_, text)| &**text), self.formats.clone(), None)
    }

    /// The same text by text, each with the place it is typed in; without those that can name no file.
    pub(crate) fn on_id_by_place(&self) -> Vec<(TextPlace<'doc>, BuildTexts)> {
        self.by_place(self.on_id.iter().map(|(place, text)| (*place, &**text)))
    }

    fn by_place<'said>(&self, texts: impl Iterator<Item = (TextPlace<'doc>, &'said str)>) -> Vec<(TextPlace<'doc>, BuildTexts)> {
        texts.filter_map(|(place, text)| Some((place, BuildTexts::of([text], self.formats.clone(), None)?))).collect()
    }

    /// Those that may name a model's file, in the library `shelf`; none where none can. The folder the build works in is said as a shell is told it too.
    fn of_models(self, shelf: &Shelf) -> Option<BuildTexts> {
        let is_of_it = |place: &TextPlace| matches!(place, TextPlace::Field { name, .. } if *name == Field::WORKDIR.name());
        let works_in = self.own.iter().filter(|(place, _)| is_of_it(place));
        let goes_to: Vec<String> = works_in.map(|(_, folder)| Unsaid::going_to(folder)).collect();
        let (own, on_id) = (self.own.iter().map(|(_, text)| *text), self.on_id.iter().map(|(_, text)| &**text));
        let said = own.chain(on_id).chain(self.elsewhere.iter().copied()).chain(goes_to.iter().map(String::as_str));
        BuildTexts::of(said, self.formats, Some(shelf))
    }
}

impl BuildTexts {
    /// The fields an operator types words in.
    const FIELDS: [Field; 4] = [Field::EXTRA_ARGS, Field::COMMAND, Field::ENV, Field::WORKDIR];

    /// Of `texts`: those that can name a file, a folder in them, a value that may be one, or a file's ending. None where no text can, as in most builds:
    /// every file of the library is asked of each. `shelf`: the library, whose links a step up is taken by and whose names a part of one is read by; none for
    /// whoever asks of another folder.
    fn of<'said>(texts: impl IntoIterator<Item = &'said str>, formats: WeightFormats, shelf: Option<&Shelf>) -> Option<Self> {
        let endings = formats.endings();
        let is_a_file = |word: &str| RelPath::ends_as_a_file(word) || endings.iter().any(|ending| word.contains(ending.as_str()));
        let may_name = |text: &str| text.contains('/') || text.contains(Spot::CLOSED) || text.split(Spot::parts).any(is_a_file);
        let texts: Vec<&str> = texts.into_iter().collect();
        let goes = texts.iter().any(|text| Unsaid::goes(text));
        let goes_anywhere = texts.iter().any(|text| Unsaid::goes_anywhere(text));
        let texts: Vec<String> = texts.into_iter().map(Self::plain_text).collect();
        let read = Self::filled(&texts, goes, shelf).and_then(|texts| {
            // From the folder a build goes to work in any word may be a path.
            let texts: Vec<String> = texts.into_iter().filter(|text| goes || may_name(text)).collect();
            let is_read = texts.iter().all(|text| text.matches(Self::UP).count() <= Self::STEPS);
            is_read.then(|| Some((Unsaid::of(&texts, goes_anywhere)?, Self::stepped(&texts, shelf)?))).flatten()
        });
        let Some((unsaid, said)) = read else {
            return Some(Self { said: String::new(), unsaid: Unsaid::default(), goes, unread: true, formats });
        };
        (!said.is_empty()).then_some(Self { said, unsaid, goes, unread: false, formats })
    }

    /// `text`, or a path of the library, as the two are compared: without a shell's quotes and backslashes, one slash between two folders, and
    /// every part of a split model by one name, for a build that names one part reads them all.
    pub(super) fn plain(text: &str) -> String {
        let bare = text.replace(['"', '\'', '\\'], "");
        let mut folders = bare.split('/');
        let first = folders.next();
        let said: Vec<&str> = first.into_iter().chain(folders.filter(|folder| !matches!(*folder, "" | "."))).collect();
        let mut plain = said.join("/");
        for (at, _) in plain.clone().match_indices("-of-") {
            let number = at.saturating_sub(5)..at;
            if plain
                .get(number.clone())
                .is_some_and(|number| number.len() == 5 && number.bytes().all(|digit| digit.is_ascii_digit()))
            {
                plain.replace_range(number, "00000");
            }
        }
        plain
    }

    /// Whether a text names `rel`, a file or a folder of the library: itself, or something in it, under whatever folder; by the end of its
    /// path, where no folder is said before it or one nobody knows; or by a folder that holds it, said to its end. A text that was not read may.
    pub(crate) fn name(&self, rel: &str) -> bool {
        self.name_sought(&Sought::of(rel))
    }

    fn name_sought(&self, sought: &Sought) -> bool {
        let rel = &sought.rel;
        let over_it = |folder: &str| {
            self.spots(folder).any(|spot| {
                (spot.after_a_folder() || spot.begins())
                    && (folder.contains('/') || spot.under_a_root())
                    && (spot.ends() || spot.holds_any())
                    && sought.is_told(folder, &spot)
            })
        };
        // A folder stands in no text where the one around it does not.
        self.unread || self.say(sought) || Self::folders(rel).take_while(|folder| self.said.contains(folder)).any(over_it)
    }

    /// Whether a text says `rel` itself, or something in it, under whatever folder; or the end of its path, where no folder is said before it or one nobody
    /// knows.
    fn say(&self, sought: &Sought) -> bool {
        let rel = &sought.rel;
        let names_it = |path: &str| path.contains('/') || !sought.keeps_its_name && self.formats.walked(path);
        let begins = |spot: &Spot, path: &str| spot.begins() && names_it(path);
        let is_here = |spot: &Spot| (spot.after_a_folder() || begins(spot, rel)) && (spot.after.starts_with('/') || spot.ends());
        let itself = |spot: Spot| is_here(&spot) && sought.is_told(rel, &spot);
        let is_an_end = |spot: Spot, path: &str| (begins(&spot, path) || spot.in_any_folder()) && spot.ends();
        let by_its_end = |path: &str| self.spots(path).any(|spot| is_an_end(spot, path)) && sought.is_meant(rel, path);
        self.said_ends(rel).any(|path| by_its_end(path) || path.len() == rel.len() && self.spots(rel).any(itself))
    }

    /// Whether a text needs `rel` of the library: it names it (`name`), or says the folder it is, or one around it, by the end of the folder's path alone,
    /// after a place nobody knows — `../Q4`, `$SHELF/maker/Q4` (#768). Every folder of that end may be the one. The place by itself, `..` or `$SHELF`,
    /// says no name and holds nothing: one build would keep the whole library from the clean-up; and so would a folder of a common name, `default`,
    /// where a mark after the file said in it were taken for a pattern. A folder is needed for what is said in it as well: it goes whole. The folder the
    /// build goes to work in may be the library's own, and any word a folder at its top: `cd /mnt/models && serve Talk-2B`. No engine's version is asked so:
    /// a start says `$BIN/llama-server`, and means a program.
    pub(super) fn hold(&self, sought: &Sought, shelf: &Shelf) -> bool {
        let rel = &sought.rel;
        let is_a_whole =
            |folder: &str| self.unsaid.say_an_end(folder, |end, spot| spot.holds_all() && sought.is_meant(folder, end));
        let is_a_word = |top: &str| {
            let mut words = self.spots(top).filter(|spot| spot.begins() || spot.after_a_folder());
            words.any(|spot| spot.holds_all() && sought.is_told(top, &spot))
        };
        self.name_sought(sought)
            || self.goes && rel.split('/').next().is_some_and(is_a_word)
            || Self::folders(rel).chain([rel.as_str()]).any(is_a_whole)
            || self.say_something_in(rel, shelf, |end, spot| spot.goes_on() && sought.is_meant(rel, end))
    }

    /// Whether a text names a file that lies right in a folder around `rel`: a program that is handed the file finds `rel` beside it (`OwnStart`, #768).
    pub(super) fn name_beside(&self, sought: &Sought, shelf: &Shelf) -> bool {
        self.name_one_beside(sought, shelf, |_| true)
    }

    /// Whether a text names a file of weights right in a folder around `rel`, and the folder is one model of them: a start that is handed the one reads the
    /// others too (`Owners::of_model_around`, #768).
    pub(super) fn name_weights_beside(&self, sought: &Sought, shelf: &Shelf) -> bool {
        self.name_one_beside(sought, shelf, |file| file.ends_with(SafetensorsHeader::ENDING))
    }

    /// Whether a text names a file, one `is_it` tells, that lies right in a folder around what is sought.
    fn name_one_beside(&self, sought: &Sought, shelf: &Shelf, is_it: impl Fn(&str) -> bool) -> bool {
        Self::folders(&sought.rel).any(|folder| {
            let mut said = self.spots(folder).filter(|spot| spot.after_a_folder() || spot.begins());
            let by_an_end = |end: &str, spot: &Spot| spot.holds_a_file(&is_it) && sought.is_meant(folder, end);
            said.any(|spot| spot.holds_a_file(&is_it)) || self.say_something_in(folder, shelf, by_an_end)
        })
    }

    /// The files of the library a text may mean by a name right behind a folder nobody says, `$DIR/x.gguf`: each that bears it. A name every model's folder has
    /// tells none: `$HOME/config.json` is some program's own, and one such line would keep every model that is a folder.
    pub(super) fn right_behind(&self, shelf: &Shelf) -> Vec<String> {
        let names = self.unsaid.files().into_iter().filter(|name| !WeightEndings::is_kept_aside(name));
        names.flat_map(|name| shelf.named(name)).collect()
    }

    /// Whether a text names the file `rel` as a file, by its name or by a pattern in its folder, and not by a folder alone: a program that is handed a link may
    /// look beside the file it leads to (`OwnStart`, #768). A folder of links is a model of its own.
    pub(super) fn name_as_a_file(&self, sought: &Sought, shelf: &Shelf) -> bool {
        self.say(sought) || self.hold(sought, shelf) && self.name_beside(sought, shelf)
    }

    /// Whether a text says something in `folder`, told by `goes_on`, by an end of the folder's path, and it may lie there (`Shelf::may_have`): any end after a
    /// folder nobody says. With no folder before it, in the one the start works in, or behind a step up, for the folder left may be a link, a path is told by two
    /// names or by the file it goes on to: `maker/M` is how a repository is called.
    fn say_something_in(&self, folder: &str, shelf: &Shelf, goes_on: impl Fn(&str, &Spot) -> bool) -> bool {
        let lies_there =
            |end: &str, spot: &Spot| goes_on(end, spot) && shelf.may_have(folder, end, |place| spot.goes_on_to(place));
        let is_a_path =
            |end: &str, spot: &Spot| (spot.begins() || spot.in_any_folder()) && (end.contains('/') || spot.goes_on_to_a_file());
        let is_said = |end: &str| self.spots(end).any(|spot| is_a_path(end, &spot) && lies_there(end, &spot));
        self.unsaid.say_an_end(folder, lies_there) || self.said_ends(folder).any(is_said)
    }

    /// The folders around `rel`, each from the library's root.
    pub(super) fn folders(rel: &str) -> impl Iterator<Item = &str> {
        rel.match_indices('/').map(|(at, _)| rel.split_at(at).0)
    }

    /// Every end of `path` by whole folders: its last name, its last two, and so on to all of it.
    pub(super) fn ends(path: &str) -> impl Iterator<Item = &str> {
        path.rmatch_indices('/').map(|(at, slash)| path.split_at(at + slash.len()).1).chain([path])
    }

    /// Those that stand in the texts. Most rows of a list stand in none, and one look for the last name tells it: no longer end is there without it.
    fn said_ends<'path>(&self, path: &'path str) -> impl Iterator<Item = &'path str> {
        Self::ends(path).take_while(|end| self.said.contains(end))
    }

    /// Whether a text says the name of the file `rel`, whatever folder is before it: a start may read a copy of it elsewhere on its machine (`Shelf`,
    /// #768).
    pub(super) fn say_its_name(&self, Sought { rel, .. }: &Sought) -> bool {
        let name = RelPath::name(rel);
        RelPath::ends_as_a_file(name) && self.spots(name).any(|spot| (spot.after_a_folder() || spot.begins()) && spot.ends())
    }

    /// Whether a path may begin right after `before`: behind a folder, a mark, a space or nothing.
    pub(super) fn begins_after(before: &str) -> bool {
        let spot = Spot { before, after: "" };
        spot.begins() || spot.after_a_folder()
    }

    /// Every place `path` stands at. Most of what a list asks for stands nowhere: one quick look tells that, and no search begins.
    fn spots<'said>(&'said self, path: &'said str) -> impl Iterator<Item = Spot<'said>> {
        let places = self.said.contains(path).then(|| self.said.match_indices(path));
        places.into_iter().flatten().map(|(at, found)| {
            let (before, rest) = self.said.split_at(at);
            Spot { before, after: rest.split_at(found.len()).1 }
        })
    }
}

impl ModelGc<'_> {
    /// The texts of the build in `slot`, wherever they are said, over the library `shelf`. None where none of them can name a file.
    pub(super) fn texts(&self, doc: &Document, slot: &Value, shelf: &Shelf) -> Option<BuildTexts> {
        #[cfg(test)]
        crate::tests::DocumentHeld::forbid("runner lookups for model references");
        self.said(doc, slot).of_models(shelf)
    }

    /// The texts a start of the build in `slot` takes words from: the one list of the places a path may be typed in. The clean-up looks for a file of
    /// the library in them, and whoever takes an engine's version away (`fleet::engine_moves`, #760) for its folder.
    pub(crate) fn said<'doc>(&self, doc: &'doc Document, slot: &'doc Value) -> StartTexts<'doc> {
        let config = slot.get("config").unwrap_or(&Value::Null);
        // absent-ok: a build whose engine ID is gone has no line of its engine's to read; it does not start.
        let target = EngineIds::slot_target(doc, &self.app.runners, slot).ok();
        // An engine with no engine ID has nobody to say which fields its builds keep: their form shows every one.
        let kept =
            target.as_ref().and_then(|(engine, _, row)| ServiceFields::on(Some(row.as_ref()?), self.app.runners.get(engine)));
        let row = target.and_then(|(_, _, row)| row);
        let place = |name: &'doc str| TextPlace::Field { name, kept: kept.as_ref().is_none_or(|kept| kept.contains(&name)) };
        let (mut own, mut on_id, mut elsewhere) = (Vec::new(), Vec::new(), Vec::new());
        for field in BuildTexts::FIELDS {
            own.extend(Self::strings(field.in_value(config)).into_iter().map(|text| (place(field.name()), text)));
        }
        for (id, value) in slot.get("values").and_then(Value::as_object).into_iter().flatten() {
            let alias = doc.get("paramEntries").and_then(|aliases| aliases.get(id));
            // An alias somebody deleted has no name any more: its value stays by the key of the record.
            let name = alias.and_then(|alias| alias.get("name")).and_then(Value::as_str).unwrap_or(id);
            own.extend(Self::strings(Some(value)).into_iter().map(|text| (TextPlace::Value(name), text)));
            let commands = alias.and_then(|alias| alias.get("commands")).and_then(Value::as_object);
            for (number, command) in commands.into_iter().flatten() {
                let said = Self::strings(Some(command));
                if row.as_ref().is_some_and(|row| row.number == *number) {
                    on_id.extend(said.into_iter().map(|text| (TextPlace::Command(name), Cow::Borrowed(text))));
                } else {
                    elsewhere.extend(said);
                }
            }
        }
        let settings = BuildFields::of_value(config);
        let files = self.app.runners.for_gc(&settings).row().model_files;
        let model = self.app.runners.for_config(&settings).row().model_field;
        let mut beside = Vec::new();
        let from_a_root = |text: &&str| text.trim_start().starts_with(['/', '~', '$']);
        // The slot's own word for its model: a start reads the field's (#772), and a request its machine kept from before may read this one.
        let model_word = slot.get("model").and_then(Value::as_str).filter(from_a_root);
        own.extend(model_word.map(|text| (place(Field::MODEL_FILE.name()), text)));
        for (field, said) in config.as_object().into_iter().flatten() {
            let of_a_model = files.contains(&field.as_str()) || model == Some(field.as_str());
            let text = said.as_str().filter(from_a_root).map(|text| (place(field), text));
            if of_a_model { &mut own } else { &mut beside }.extend(text);
        }
        on_id.extend(row.and_then(|row| row.launch).map(|launch| (TextPlace::Line, Cow::Owned(launch.command))));
        StartTexts { own, beside, on_id, elsewhere, formats: self.app.runners.weight_formats() }
    }

    /// The strings in `value`, wherever they stand in it.
    fn strings(value: Option<&Value>) -> Vec<&str> {
        match value {
            Some(Value::String(text)) => vec![text],
            Some(Value::Array(items)) => items.iter().flat_map(|item| Self::strings(Some(item))).collect(),
            Some(Value::Object(fields)) => fields.values().flat_map(|item| Self::strings(Some(item))).collect(),
            _ => Vec::new(),
        }
    }
}
