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
use crate::domain::build_fields::Field;
use crate::domain::engine_ids::EngineIds;
use std::borrow::Cow;

#[cfg(test)]
mod tests;

/// The texts of one build, as a file is looked for in them.
#[derive(Debug)]
pub(crate) struct BuildTexts {
    /// All of them, each on its own line, as `plain` writes a path.
    said: String,
    /// What a file is known by when no folder is said before its name: any other word of a text may be a folder's name.
    formats: WeightFormats,
}

/// The texts a start of one build takes words from, by where they are said (`ModelGc::said`).
pub(crate) struct StartTexts<'doc> {
    /// In the build itself: what an operator types in it, the values of its aliases, and a field its engine reads a file or a model by where it says the
    /// path from the root of the machine or from a home folder, as a scout takes one (`ModelFetcher::without_copy`).
    own: Vec<&'doc str>,
    /// Every other field of the build that says such a path: a chat template, a certificate. Its engine reads no model by them, so the clean-up asks
    /// none.
    beside: Vec<&'doc str>,
    /// On the engine ID it starts on: the words of its aliases' commands there, and the ID's own line.
    on_id: Vec<Cow<'doc, str>>,
    /// The words of those commands on every other engine ID: this start says none of them, and the next one may, once the build is put there.
    elsewhere: Vec<&'doc str>,
    formats: WeightFormats,
}

impl StartTexts<'_> {
    /// What the build itself says; none where none of it can name a file.
    pub(crate) fn own(&self) -> Option<BuildTexts> {
        BuildTexts::of(self.own.iter().chain(&self.beside).copied(), self.formats.clone())
    }

    /// What is said on the engine ID it starts on; none where none of it can name a file.
    pub(crate) fn on_id(&self) -> Option<BuildTexts> {
        BuildTexts::of(self.on_id.iter().map(|text| &**text), self.formats.clone())
    }

    /// Those that may name a model's file; none where none can.
    fn of_models(self) -> Option<BuildTexts> {
        let said = self.own.iter().copied().chain(self.on_id.iter().map(|text| &**text)).chain(self.elsewhere.iter().copied());
        BuildTexts::of(said, self.formats)
    }
}

/// Where a path, or an end of one, stands in a text: what is said before it and after it.
struct Spot<'said> {
    before: &'said str,
    after: &'said str,
}

impl Spot<'_> {
    /// What parts a path from the words around it besides a space: a flag's `=`, the marks of a list, the shell's own.
    const MARKS: &'static str = "=,;:|&()<>{}`";
    /// What the shell fills in: a variable, a command by either of its two spellings, a pattern.
    const FILLED: &'static str = "$`)*?[{}";

    fn parts(letter: char) -> bool {
        letter.is_whitespace() || Self::MARKS.contains(letter)
    }

    /// Whether a folder is said right before it.
    fn after_a_folder(&self) -> bool {
        self.before.ends_with('/')
    }

    /// Whether the path begins here.
    fn begins(&self) -> bool {
        self.before.chars().next_back().is_none_or(Self::parts)
    }

    /// Whether the path ends here, a slash after its folder aside.
    fn ends(&self) -> bool {
        self.after.strip_prefix('/').unwrap_or(self.after).chars().next().is_none_or(Self::parts)
    }

    /// Whether it lies in a folder nobody says: a variable, a pattern, `.` or `..`.
    fn in_any_folder(&self) -> bool {
        let folder = self.before.strip_suffix('/').and_then(|said| said.rsplit(Self::between_folders).next());
        folder.is_some_and(|folder| folder.ends_with('.') || folder.contains(Self::filled))
    }

    /// Whether all that lies in it is meant: the next folder, or the file, is a variable, a pattern or `.`.
    fn holds_any(&self) -> bool {
        let next = self.after.strip_prefix('/').and_then(|said| said.split(Self::between_folders).next());
        next.is_some_and(|next| next == "." || next.contains(Self::filled))
    }

    /// Whether it lies under the root of the machine, a home folder or a variable: `maker/M` is how a repository is called, and no folder.
    fn under_a_root(&self) -> bool {
        self.before.rsplit(Self::parts).next().is_some_and(|path| path.starts_with(['/', '~', '$']))
    }

    fn between_folders(letter: char) -> bool {
        letter == '/' || letter.is_whitespace()
    }

    fn filled(letter: char) -> bool {
        Self::FILLED.contains(letter)
    }
}

impl BuildTexts {
    /// The fields an operator types words in.
    const FIELDS: [Field; 4] = [Field::EXTRA_ARGS, Field::COMMAND, Field::ENV, Field::WORKDIR];

    /// Of `texts`: those that can name a file, a folder in them or a file's ending. None where no text can, as in most builds: every file of
    /// the library is asked of each.
    fn of<'said>(texts: impl IntoIterator<Item = &'said str>, formats: WeightFormats) -> Option<Self> {
        let endings = formats.endings();
        let may_name = |text: &&str| text.contains('/') || endings.iter().any(|ending| text.contains(ending.as_str()));
        let said = texts.into_iter().filter(may_name).map(Self::plain).collect::<Vec<_>>().join("\n");
        (!said.is_empty()).then_some(Self { said, formats })
    }

    /// `text`, or a path of the library, as the two are compared: without a shell's quotes and backslashes, one slash between two folders, and
    /// every part of a split model by one name, for a build that names one part reads them all.
    fn plain(text: &str) -> String {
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
    /// path, where no folder is said before it or one nobody knows; or by a folder that holds it, said to its end.
    pub(crate) fn name(&self, rel: &str) -> bool {
        let rel = Self::plain(rel);
        let begins = |spot: &Spot, path: &str| spot.begins() && (path.contains('/') || self.formats.walked(path));
        let itself = |spot: Spot| (spot.after_a_folder() || begins(&spot, &rel)) && (spot.after.starts_with('/') || spot.ends());
        let by_its_end = |path: &str| self.spots(path).any(|spot| (begins(&spot, path) || spot.in_any_folder()) && spot.ends());
        let over_it = |folder: &str| {
            self.spots(folder).any(|spot| {
                (spot.after_a_folder() || spot.begins())
                    && (folder.contains('/') || spot.under_a_root())
                    && (spot.ends() || spot.holds_any())
            })
        };
        let mut cuts = rel.match_indices('/').map(|(at, slash)| (rel.split_at(at).0, rel.split_at(at + slash.len()).1));
        self.spots(&rel).any(itself) || cuts.any(|(folder, path)| by_its_end(path) || over_it(folder))
    }

    /// Every place `path` stands at.
    fn spots<'said>(&'said self, path: &'said str) -> impl Iterator<Item = Spot<'said>> {
        self.said.match_indices(path).map(|(at, found)| {
            let (before, rest) = self.said.split_at(at);
            Spot { before, after: rest.split_at(found.len()).1 }
        })
    }
}

impl ModelGc<'_> {
    /// The texts of the build in `slot`, wherever they are said. None where none of them can name a file.
    pub(super) fn texts(&self, doc: &Document, slot: &Value) -> Option<BuildTexts> {
        self.said(doc, slot).of_models()
    }

    /// The texts a start of the build in `slot` takes words from: the one list of the places a path may be typed in. The clean-up looks for a file of
    /// the library in them, and whoever takes an engine's version away (`fleet::engine_moves`, #760) for its folder.
    pub(crate) fn said<'doc>(&self, doc: &'doc Document, slot: &'doc Value) -> StartTexts<'doc> {
        let config = slot.get("config").unwrap_or(&Value::Null);
        // absent-ok: a build whose engine ID is gone has no line of its engine's to read; it does not start.
        let row = EngineIds::slot_target(doc, &self.app.runners, slot).ok().and_then(|(_, _, row)| row);
        let (mut own, mut on_id, mut elsewhere): (Vec<&str>, Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new(), Vec::new());
        for field in BuildTexts::FIELDS {
            Self::strings(field.in_value(config), &mut own);
        }
        for (id, value) in slot.get("values").and_then(Value::as_object).into_iter().flatten() {
            Self::strings(Some(value), &mut own);
            let alias = doc.get("paramEntries").and_then(|aliases| aliases.get(id));
            let commands = alias.and_then(|alias| alias.get("commands")).and_then(Value::as_object);
            for (number, command) in commands.into_iter().flatten() {
                let here = row.as_ref().is_some_and(|row| row.number == *number);
                Self::strings(Some(command), if here { &mut on_id } else { &mut elsewhere });
            }
        }
        let settings = BuildFields::of_value(config);
        let files = self.app.runners.for_gc(&settings).row().model_files;
        let model = self.app.runners.for_config(&settings).row().model_field;
        let mut beside: Vec<&str> = Vec::new();
        for (field, said) in config.as_object().into_iter().flatten() {
            let from_a_root = |text: &&str| text.trim_start().starts_with(['/', '~']);
            let of_a_model = files.contains(&field.as_str()) || model == Some(field.as_str());
            if of_a_model { &mut own } else { &mut beside }.extend(said.as_str().filter(from_a_root));
        }
        let line = row.and_then(|row| row.launch).map(|launch| Cow::Owned(launch.command));
        let on_id = on_id.into_iter().map(Cow::Borrowed).chain(line).collect();
        StartTexts { own, beside, on_id, elsewhere, formats: self.app.runners.weight_formats() }
    }

    /// The strings in `value`, wherever they stand in it.
    fn strings<'doc>(value: Option<&'doc Value>, out: &mut Vec<&'doc str>) {
        match value {
            Some(Value::String(text)) => out.push(text),
            Some(Value::Array(items)) => items.iter().for_each(|item| Self::strings(Some(item), out)),
            Some(Value::Object(fields)) => fields.values().for_each(|item| Self::strings(Some(item), out)),
            _ => {}
        }
    }
}
