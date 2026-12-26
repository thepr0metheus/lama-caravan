//! One place in a text where a path of the library, or an end of one, is said: what the marks and the folders around it make of it.

use crate::models::walk::RelPath;

/// Where a path, or an end of one, stands in a text: what is said before it and after it.
pub(super) struct Spot<'said> {
    pub(super) before: &'said str,
    pub(super) after: &'said str,
}

impl Spot<'_> {
    /// What closes a value the shell fills in, a variable's or a command's: a path may go on right after it, for the value may end with a slash.
    pub(super) const CLOSED: [char; 3] = [')', '}', '`'];

    /// What parts a path from the words around it besides a space: a flag's `=`, the marks of a list, the shell's own. A deletion asks it of every letter of the
    /// texts of all builds, for each file and many times over, so it is a pattern and no string to look in.
    fn is_a_mark(letter: char) -> bool {
        matches!(letter, '=' | ',' | ';' | ':' | '|' | '&' | '(' | ')' | '<' | '>' | '{' | '}' | '[' | ']' | '`')
    }

    pub(super) fn parts(letter: char) -> bool {
        letter.is_whitespace() || Self::is_a_mark(letter)
    }

    /// Whether a folder is said right before it.
    pub(super) fn after_a_folder(&self) -> bool {
        self.before.ends_with('/')
    }

    /// Whether the path begins here.
    pub(super) fn begins(&self) -> bool {
        self.before.chars().next_back().is_none_or(Self::parts)
    }

    /// Whether the path ends here, a slash after its folder aside.
    pub(super) fn ends(&self) -> bool {
        self.after.strip_prefix('/').unwrap_or(self.after).chars().next().is_none_or(Self::parts)
    }

    /// The folder said right before it.
    fn folder(&self) -> Option<&str> {
        self.before.strip_suffix('/').and_then(|said| said.rsplit(Self::between_folders).next())
    }

    /// Whether it lies in a folder nobody says: a variable, a pattern, `.` or `..`.
    pub(super) fn in_any_folder(&self) -> bool {
        self.folder().is_some_and(|folder| folder.ends_with('.') || folder.contains(Self::filled))
    }

    /// Whether all that lies in it is meant: the next folder, or the file, is a variable, a pattern or `.`.
    pub(super) fn holds_any(&self) -> bool {
        let next = self.after.strip_prefix('/').and_then(|said| said.split(Self::between_folders).next());
        next.is_some_and(|next| next == "." || next.contains(Self::filled))
    }

    /// Whether one file right in it is said next, by its whole name: `x.gguf`, whatever mark is after it, and not `*.gguf`.
    pub(super) fn holds_one_file(&self) -> bool {
        let next = self.after.strip_prefix('/').and_then(|said| said.split(|letter| letter == '/' || Self::parts(letter)).next());
        next.is_some_and(|next| RelPath::ends_as_a_file(next) && !next.contains(Self::filled))
    }

    /// Whether a file right in it is said next, and no folder: a name with an ending, and one `is_it` tells. One may have spaces in it; a flag or a path is no
    /// part of one.
    pub(super) fn holds_a_file(&self, is_it: impl Fn(&str) -> bool) -> bool {
        let next =
            self.after.strip_prefix('/').and_then(|said| said.split(|mark: char| mark == '\n' || Self::is_a_mark(mark)).next());
        let mut words =
            next.into_iter().flat_map(str::split_whitespace).take_while(|word| !word.starts_with('-') && !word.contains('/'));
        words.any(|word| RelPath::ends_as_a_file(word) && is_it(word))
    }

    /// Whether the folder here is meant whole: it is said to its end, or what is in it by a pattern. The mark after one file's name is no pattern.
    pub(super) fn holds_all(&self) -> bool {
        self.ends() || self.holds_any() && !self.holds_one_file()
    }

    /// Whether something is said in the folder here, and it is not said to its end.
    pub(super) fn goes_on(&self) -> bool {
        self.after.starts_with('/') && !self.ends()
    }

    /// Whether what is said in the folder here is a file, right in it or deeper.
    pub(super) fn goes_on_to_a_file(&self) -> bool {
        self.after.split(Self::parts).next().is_some_and(RelPath::ends_as_a_file) || self.holds_a_file(|_| true)
    }

    /// Whether what is said in the folder here may be `place`, a path from it: the place itself, a folder on the way to it, a pattern, or what lies behind it,
    /// for it may be a link. A program may be told the beginning of its files' names too, `model` of `model.safetensors`.
    pub(super) fn goes_on_to(&self, place: &str) -> bool {
        let mut here = Spot { before: self.before, after: self.after };
        for name in place.split('/') {
            if here.holds_all() {
                return true;
            }
            let Some(said) = here.after.strip_prefix('/') else { return false };
            let Some(after) = said.strip_prefix(name) else {
                let (word, after) = said.split_at(said.find(|letter| letter == '/' || Self::parts(letter)).unwrap_or(said.len()));
                return name.starts_with(word) && Spot { before: word, after }.ends();
            };
            here = Spot { before: name, after };
        }
        here.ends() || here.after.starts_with('/')
    }

    /// Whether it lies under the root of the machine, a home folder, a variable, the folder the start works in or one above it: `/m/M`, `./m/M`, `../m/M`.
    /// `maker/M` is how a repository is called, and no folder.
    pub(super) fn under_a_root(&self) -> bool {
        self.before.rsplit(Self::parts).next().is_some_and(|path| path.starts_with(['/', '~', '$', '.']))
    }

    fn between_folders(letter: char) -> bool {
        letter == '/' || letter.is_whitespace()
    }

    /// What the shell fills in: a variable, a command by either of its two spellings, a pattern.
    pub(super) fn filled(letter: char) -> bool {
        matches!(letter, '$' | '`' | ')' | '*' | '?' | '[' | '{' | '}')
    }
}
