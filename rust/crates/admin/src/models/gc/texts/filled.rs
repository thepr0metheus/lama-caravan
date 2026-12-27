//! What a shell makes of a text before a start reads its words, as far as the texts of the build or the library say it (#793): `$MODEL` is what a text sets it
//! to, and `Talk*` each name of the library that fits. The other rules know a name by all its letters, so a model said in such a way was nobody's, and the
//! clean-up offered it.
//!
//! What is filled in stands beside the text and not in its place: nobody here runs the shell, and a value may be set twice. A list, `{Talk,Other}-2B`, is each of
//! its words. What no text sets, `$SHELF`, stays a folder nobody says (`Unsaid`), and a pattern that says no letter of a name, `*`, names nothing.

use super::{BuildTexts, Spot, Unsaid};
use crate::domain::aliases::PartMask;
use crate::models::gc::shelf::Shelf;
use crate::models::walk::RelPath;
use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

impl BuildTexts {
    /// `text` of a build as paths are looked for in it: `plain`, and a folder said by its own dot, `M/.`, as one said to its end.
    pub(super) fn plain_text(text: &str) -> String {
        let plain = Self::plain(text);
        let mut pieces = plain.split("/.");
        let mut said = pieces.next().unwrap_or(&plain).to_string();
        for piece in pieces {
            said.push_str(if piece.chars().next().is_none_or(Spot::parts) { "/" } else { "/." });
            said.push_str(piece);
        }
        said
    }

    /// `texts`, each as `plain_text` writes it, and beside them what a shell makes of them: one variable or one list more filled in each time, and where nothing is
    /// left to fill in, every name of the library `shelf` for a part of one. None where that comes to more than `Unsaid::ROOM`: the build needs every file then.
    /// `goes`: the build goes to work in a folder it says, and any word may be a path from there.
    pub(super) fn filled(texts: &[String], goes: bool, shelf: Option<&Shelf>) -> Option<Vec<String>> {
        let values = Values::of(texts);
        // absent-ok: where nobody walked the library no name fits a part of one. Few builds ask for the names, so they are made then.
        let names = LazyCell::new(|| shelf.map(Shelf::names).unwrap_or_default());
        let (mut said, mut ahead, mut room) = (BTreeSet::new(), texts.to_vec(), Unsaid::ROOM);
        while let Some(text) = ahead.pop() {
            let filled =
                Some(values.filled_in(&text)).filter(|filled| !filled.is_empty()).unwrap_or_else(|| Self::unlisted(&text));
            let marked = Self::without_sets(&text);
            let parts = if filled.is_empty() { PartOfName::all_in(&marked, goes) } else { Vec::new() };
            for path in parts.iter().flat_map(|part| part.fitting(&names, shelf)) {
                room = room.checked_sub(path.len())?;
                said.insert(path);
            }
            for more in filled {
                room = room.checked_sub(more.len())?;
                if !said.contains(&more) {
                    ahead.push(more);
                }
            }
            said.insert(text);
        }
        Some(said.into_iter().collect())
    }

    /// `text` with the first list in it said by each of its words, `{Talk,Other}-2B`; nothing where it has none. A value in braces is no list, nor is an object of
    /// JSON.
    fn unlisted(text: &str) -> Vec<String> {
        let is_of_no_list = |mark: char| !matches!(mark, ',' | ' ') && Spot::parts(mark);
        let is_a_list = |inner: &str| inner.contains(',') && !inner.starts_with(' ') && !inner.contains(is_of_no_list);
        let mut open = None;
        for (at, mark) in text.match_indices(['{', '}']) {
            if mark == "{" {
                open = Some(text.split_at(at)).filter(|(before, _)| !before.ends_with('$'));
            } else if let Some((before, rest)) = open.take()
                && let Some((inner, after)) = rest.strip_prefix('{').and_then(|rest| rest.split_once('}'))
                && is_a_list(inner)
            {
                return inner.split(',').map(|word| format!("{before}{word}{after}")).collect();
            }
        }
        Vec::new()
    }

    /// `text` with a letter nobody says, `?`, for each set of them, `[TX]alk-2B`: the marks of a set part two words.
    fn without_sets(text: &str) -> String {
        let mut pieces = text.split('[');
        let mut said = pieces.next().unwrap_or(text).to_string();
        for piece in pieces {
            let set = piece
                .split_once(']')
                .filter(|(set, _)| !set.is_empty() && !set.contains(|letter| letter == '/' || Spot::parts(letter)));
            let (mark, rest) = set.map_or(("[", piece), |(_, rest)| ("?", rest));
            said.push_str(mark);
            said.push_str(rest);
        }
        said
    }
}

/// What the texts of a build set its variables to, by their names.
struct Values<'said>(BTreeMap<&'said str, BTreeSet<&'said str>>);

impl<'said> Values<'said> {
    /// In `texts`: `MODEL=Talk-2B`, `export MODEL=Talk-2B`, and what is taken where the variable is not set, `${MODEL:-Talk-2B}`. The quotes are gone, so a space ends
    /// a value or is of it: both are read. One that says its own variable, `PATH=/x:$PATH`, is none: it would be filled in without an end.
    fn of(texts: &'said [String]) -> Self {
        let mut values: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        let set = texts.iter().flat_map(|text| text.match_indices('=').map(move |(at, _)| text.split_at(at)));
        let set = set.flat_map(|(before, after)| Self::set_by(before, after.strip_prefix('=').unwrap_or(after)));
        let unset =
            texts.iter().flat_map(|text| text.match_indices("${").map(move |(at, sign)| text.split_at(at + sign.len()).1));
        let unset = unset.filter_map(Self::where_not_set);
        for (name, value) in set.chain(unset).filter(|(name, _)| !name.is_empty()) {
            if value.contains(char::is_alphanumeric) && !Self::said_in(value).any(|said| said == name) {
                values.entry(name).or_default().insert(value);
            }
        }
        Self(values)
    }

    /// The variable that ends `before`, a `=`, with what `after` it sets the variable to.
    fn set_by(before: &'said str, after: &'said str) -> [(&'said str, &'said str); 2] {
        // `${MODEL:=Talk-2B}`, `MODEL+=x`.
        let before = before.strip_suffix([':', '+']).unwrap_or(before);
        let name = before.rsplit(|letter| !Self::is_of_a_name(letter)).next().unwrap_or(before);
        let (said, next) = after.split_at(Self::end_of(after));
        // `A=1 B=2`: the last word is the next name.
        let said = if next.starts_with('=') { said.rsplit_once(' ').map_or(said, |(value, _)| value) } else { said };
        [(name, said.split_whitespace().next().unwrap_or(said)), (name, said.trim())]
    }

    /// Where the value said at the beginning of `after` ends: at a mark of the shell, but for the braces of a variable in it, `${BASE}-GGUF`.
    fn end_of(after: &str) -> usize {
        let ends = |mark: char| matches!(mark, '\n' | ';' | '&' | '|' | '(' | ')' | '{' | '}' | '<' | '>' | '`' | ',' | '=');
        let mut read = 0;
        while let Some(at) = after.split_at(read).1.find(ends) {
            let (said, behind) = after.split_at(read + at);
            let variable = behind.strip_prefix('{').filter(|_| said.ends_with('$')).and_then(Self::closed);
            let Some((_, left)) = variable else { return read + at };
            read = after.len() - left.len();
        }
        after.len()
    }

    /// The variable said behind a `${`, with what is taken where it is not set.
    fn where_not_set(rest: &'said str) -> Option<(&'said str, &'said str)> {
        let (inner, _) = Self::closed(rest)?;
        let name = Self::name_of(inner);
        Some((name, inner.strip_prefix(name)?.trim_start_matches(':').strip_prefix(['-', '+'])?))
    }

    fn is_of_a_name(letter: char) -> bool {
        letter.is_ascii_alphanumeric() || letter == '_'
    }

    /// The name `rest` begins with.
    fn name_of(rest: &str) -> &str {
        rest.split(|letter| !Self::is_of_a_name(letter)).next().unwrap_or(rest)
    }

    /// What `rest`, said behind a `{`, says up to the `}` that closes it, and what is said behind that: `${A:-${B}}` holds another one.
    fn closed(rest: &str) -> Option<(&str, &str)> {
        let mut open = 1_usize;
        let end = rest.find(|letter| {
            match letter {
                '{' => open += 1,
                '}' => open -= 1,
                _ => {}
            }
            open == 0
        })?;
        let (inner, behind) = rest.split_at(end);
        Some((inner, behind.strip_prefix('}')?))
    }

    /// The variable said behind a `$`, at the beginning of `rest`, `MODEL` or `{MODEL…}`, and what is said behind it.
    fn variable(rest: &str) -> (&str, &str) {
        let in_braces = rest.strip_prefix('{').and_then(Self::closed);
        let name = Self::name_of(in_braces.map_or(rest, |(inner, _)| inner));
        (name, in_braces.map_or_else(|| rest.split_at(name.len()).1, |(_, behind)| behind))
    }

    /// The variables `text` says.
    fn said_in(text: &str) -> impl Iterator<Item = &str> {
        text.match_indices('$').map(|(at, sign)| Self::variable(text.split_at(at + sign.len()).1).0)
    }

    /// `text` with the first of its variables that has values filled in wherever it stands, by each of them.
    fn filled_in(&self, text: &str) -> Vec<String> {
        let known = Self::said_in(text).find_map(|name| self.0.get_key_value(name));
        let filled =
            |(name, values): (&&str, &BTreeSet<&str>)| values.iter().map(|value| Self::with(text, name, value)).collect();
        // absent-ok: a text with nothing to fill in has no other reading.
        known.map(filled).unwrap_or_default()
    }

    /// `text` with `value` wherever the variable `name` stands.
    fn with(text: &str, name: &str, value: &str) -> String {
        let (mut said, mut rest) = (String::new(), text);
        while let Some((before, after)) = rest.split_once('$') {
            let (variable, behind) = Self::variable(after);
            let is_it = variable == name;
            said.extend([before, if is_it { value } else { "$" }]);
            rest = if is_it { behind } else { after };
        }
        said + rest
    }
}

/// A name a text says a part of: `Talk*` in `/mnt/models/Talk*/x`.
struct PartOfName<'said> {
    /// Its path, before it and behind it.
    before: &'said str,
    after: &'said str,
    mask: PartMask,
    /// It says no more than how a file ends, `*.gguf`: one at the top of the library. Every model has a file that ends so, and is none of them.
    is_an_ending: bool,
}

impl<'said> PartOfName<'said> {
    /// The first in each path of `text`: what fits it is meant with all that lies in it.
    fn all_in(text: &'said str, goes: bool) -> Vec<Self> {
        let mut parts = Vec::new();
        let mut at = 0;
        for word in text.split_inclusive(Spot::parts) {
            let (said, rest) = text.split_at(at);
            let path = word.trim_end_matches(Spot::parts);
            let behind = rest.split_at(path.len()).1;
            at += word.len();
            let mut from = 0;
            for name in path.split('/') {
                let (before, rest) = path.split_at(from);
                let after = rest.split_at(name.len()).1;
                from += name.len() + 1;
                // Right behind a value the shell fills in, `$(cat maker)-GGUF`: a folder nobody says.
                let before =
                    if before.is_empty() && said.ends_with(Spot::CLOSED) { said.split_at(said.len() - 1).1 } else { before };
                let around = if before.is_empty() { said } else { before };
                let Some(mask) = Self::mask(around, name, if after.is_empty() { behind } else { after }) else { continue };
                if goes || path.contains('/') || before.ends_with(Spot::CLOSED) || RelPath::ends_as_a_file(&mask) {
                    parts.push(Self::of(before, &mask, after));
                }
                // A space before the word parts it from another, or is of the name: `/m/Small T*`.
                if before.is_empty()
                    && let Some((folder, first)) = said.rsplit_once('/')
                    && !first.is_empty()
                    && !first.contains(|letter| letter == '\n' || Spot::parts(letter) && !letter.is_whitespace())
                {
                    let folder = said.split_at(folder.len() + 1).0;
                    let from_there = folder.rsplit(Spot::parts).next().unwrap_or(folder);
                    parts.push(Self::of(from_there, &format!("{first}{mask}"), after));
                }
                break;
            }
        }
        parts
    }

    fn of(before: &'said str, mask: &str, after: &'said str) -> Self {
        let says_a_name = |said: &str| said.contains(char::is_alphanumeric);
        let is_an_ending = RelPath::ends_as_a_file(mask) && !mask.rsplit_once('.').is_some_and(|(name, _)| says_a_name(name));
        Self { before, after, mask: PartMask::of(mask), is_an_ending }
    }

    /// Its path with each of `names` that fits it, all there are in the library `shelf`.
    fn fitting(&self, names: &BTreeSet<&str>, shelf: Option<&Shelf>) -> Vec<String> {
        let loose = shelf.filter(|_| self.is_an_ending).map(|shelf| shelf.loose().map(String::as_str).collect());
        let fits = loose.as_ref().unwrap_or(names).iter().filter(|name| self.mask.matches(name));
        fits.map(|name| format!("{}{name}{}", self.before, self.after)).collect()
    }

    /// `name`, said between `before` and `after`, with an asterisk for what is not said of it: a mark of a pattern, a value nobody sets. None where all of it is said,
    /// or nothing.
    fn mask(before: &str, name: &str, after: &str) -> Option<String> {
        let mut mask = String::from(if before.ends_with(Spot::CLOSED) { "*" } else { "" });
        let mut pieces = name.split('$');
        mask.extend(pieces.next());
        for piece in pieces {
            mask.push('*');
            mask.push_str(piece.trim_start_matches(Values::is_of_a_name));
        }
        if after.starts_with(['[', '{', '`']) {
            mask.push('*');
        }
        let mask = mask.replace('?', "*");
        (mask.contains('*') && mask.contains(char::is_alphanumeric)).then_some(mask)
    }
}
