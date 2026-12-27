//! What a text says behind a folder nobody says: the one above, a variable, a command, a pattern. Which folder that is nobody here knows, and the path from
//! it is the end of some path of the library (#768). A step up in such a path is taken as in any other (#763): `$SHELF/maker/x/../Q4` says `maker/Q4`.

use super::BuildTexts;
use super::spot::Spot;
use crate::models::walk::RelPath;
use std::collections::BTreeSet;

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

/// The paths behind such folders in the texts of one build. Most builds say none.
#[derive(Debug, Default)]
pub(super) struct Unsaid {
    /// The texts, each on its own line.
    texts: String,
    /// Where in them such a path begins.
    places: Vec<usize>,
    /// Each of them that has steps up in it, with one more of them taken each time, to the end of its line.
    stepped: Vec<String>,
}

impl Unsaid {
    /// What is before each of them: such a folder.
    const BEFORE: &'static str = "../";
    /// The words a shell is told the folder to work in by, with any space behind them (#793).
    const GOES: [&'static str; 3] = ["cd", "chdir", "pushd"];
    /// The most letters kept of the texts with their steps taken. A path of a build that works in a folder nobody says may read on through every one behind it, so
    /// hundreds of such paths with steps up would fill the memory at every look at the library. No command says so many: its build needs every file, as one
    /// with more steps than are taken does (`BuildTexts::STEPS`).
    pub(super) const ROOM: usize = 8 << 20;
    /// The most letters a file's or a folder's name has: Linux takes 255 bytes, macOS as many letters. A text may hold pages of words, and any of them may begin
    /// a path.
    const NAME: usize = 255;

    /// Of `texts`, each as `BuildTexts::plain` writes it. `goes_anywhere`: the build works in a folder nobody says, and every path said from there lies behind it.
    /// None where the steps up in them come to more than `ROOM`.
    pub(super) fn of(texts: &[String], goes_anywhere: bool) -> Option<Self> {
        let texts = texts.join("\n");
        let mut places = Self::places_in(&texts);
        if goes_anywhere {
            places.extend(Self::said_from_there(&texts));
        }
        // From a step up nothing goes on but the next one, and behind that is a place of its own.
        places.retain(|at| !texts.split_at(*at).1.starts_with(".."));
        let (mut stepped, mut room) = (Vec::new(), Self::ROOM);
        // Most builds say none, and a deletion reads the texts of all of them before each file: no place is looked through then.
        let has_steps = texts.contains(BuildTexts::UP);
        for taken in places.iter().filter(|_| has_steps).flat_map(|at| Self::steps_taken(texts.split_at(*at).1)) {
            room = room.checked_sub(taken.len())?;
            stepped.push(taken);
        }
        Some(Self { texts, places, stepped })
    }

    /// Where a path goes on from such a folder: after its slash, or right after a value, `${SHELF}Model`. A step up out of a folder said by its name leads to
    /// no such place: the text with that step taken says where (`BuildTexts::stepping_up`). Nor is the folder the start works in one: the build's words say it
    /// themselves (`Field::WORKDIR`, `cd`) and hold all of it, and `./serve` is a program there. One they say by no name is (`goes_anywhere`).
    fn places_in(texts: &str) -> Vec<usize> {
        let goes_on = |at: &usize| texts.split_at(*at).1.starts_with(|next: char| next != '/' && !Spot::parts(next));
        let after_a_value = texts.match_indices(Spot::CLOSED).map(|(at, mark)| at + mark.len());
        let mut places: Vec<usize> = after_a_value.filter(goes_on).collect();
        // How many folders said by their names lie on the way here from the beginning of its path, or from the last folder nobody says.
        let mut said = 0_usize;
        let mut at = 0;
        for folder in texts.split_inclusive('/') {
            at += folder.len();
            let Some(folder) = folder.strip_suffix('/') else { break };
            let name = Self::last(folder, Spot::parts);
            if name.len() < folder.len() {
                said = 0;
            }
            if name == ".." && said == 0 || Self::last(folder, char::is_whitespace).contains(Spot::filled) {
                said = 0;
                places.push(at);
            } else if name == ".." {
                said -= 1;
            } else if !matches!(name, "." | "~") {
                said += 1;
            }
        }
        places
    }

    /// How a shell is told to go to work in `folder`.
    pub(super) fn going_to(folder: &str) -> String {
        format!("cd {folder}")
    }

    /// The folders `text` goes to work in, as a shell is told them (#768): `cd $SHELF`, `pushd /mnt/models`.
    pub(super) fn goes_to(text: &str) -> impl Iterator<Item = &str> {
        let ends = |mark: char| mark.is_whitespace() || ";&|<>".contains(mark);
        Self::GOES.into_iter().flat_map(move |goes| text.match_indices(goes)).filter_map(move |(at, goes)| {
            let (before, path) = (text.split_at(at).0, text.split_at(at + goes.len()).1);
            let is_a_word = path.starts_with(char::is_whitespace)
                && before.chars().next_back().is_none_or(|mark| Spot::parts(mark) || "\"'".contains(mark));
            path.split(ends).find(|word| !word.is_empty() && !word.starts_with('-')).filter(|_| is_a_word)
        })
    }

    /// Whether `text` goes to work in any folder.
    pub(super) fn goes(text: &str) -> bool {
        Self::goes_to(text).next().is_some()
    }

    /// Whether `text` goes to work in a folder nobody says, `cd $SHELF` or `cd ..` (#768): a path said from there was taken for the name of a repository, and
    /// the folder it leads to was nobody's. One whose last folder is said by its name is the build's by that name, with all in it.
    pub(super) fn goes_anywhere(text: &str) -> bool {
        Self::goes_to(text).any(|path| {
            // `cd "$SHELF"/.` goes where `cd $SHELF` does.
            let path = BuildTexts::plain_text(path);
            let folder = path.trim_end_matches('/').rsplit('/').next();
            folder.is_some_and(|folder| folder == ".." || folder.contains(Spot::filled))
        })
    }

    /// Whether `place`, a folder a build goes to work in, may be `folder` of a library (#787): `/mnt/models/oak` and `$SHELF/oak` may be `oak`. Its last folders are
    /// those of that path, up to one nobody says, or to the first where it is said from a place of its own.
    pub(super) fn may_be(place: &str, folder: &str) -> bool {
        let mut said = place.trim_end_matches('/').rsplit('/');
        for name in folder.rsplit('/') {
            let there = said.next();
            if there != Some(name) {
                return there.is_none_or(|there| there == ".." || there.contains(Spot::filled));
            }
        }
        true
    }

    /// Where a path may begin with no folder said before it: at every word that is no flag. A folder of one name, `serve Talk-2B`, is said as any value is, and
    /// nobody here tells the two apart.
    fn said_from_there(texts: &str) -> Vec<usize> {
        let mut places = Vec::new();
        let mut at = 0;
        for word in texts.split_inclusive(Spot::parts) {
            let said = word.trim_end_matches(Spot::parts);
            // `./-old` is no flag.
            let path = said.strip_prefix("./").unwrap_or(said);
            if !said.starts_with('-') && path.starts_with(|first| !"/~.".contains(first) && !Spot::filled(first)) {
                places.push(at + said.len() - path.len());
            }
            at += word.len();
        }
        places
    }

    /// What is said in `folder` after the last letter that `parts` it.
    fn last(folder: &str, parts: fn(char) -> bool) -> &str {
        folder.rsplit(parts).next().unwrap_or(folder)
    }

    /// `rest`, what goes on from such a folder, to the end of its line, with one more step up of its path taken each time. A step above its beginning leads to
    /// another folder nobody says. All of them, and not the last alone: a space parts two words or is of a name, so the last step may be another word's.
    ///
    /// A mark, a dash and a second space do the same: they end the path, or are of a folder's name, `a,b/../Q8`. So the path is read on past them too, to where
    /// another one surely begins. Of that reading a step behind a space and such a letter is taken where a name is said behind it: `maker/Q4 --log x/..` ends
    /// with another word, and is no word of all that lies in `maker`.
    fn steps_taken(rest: &str) -> impl Iterator<Item = String> {
        // A path ends where a mark comes first, and no folder is longer than a name. A text may hold pages of words, each of them a place, and one step up behind
        // them all: where no folder ends near, nothing is looked through for it.
        let goes_on = !rest.starts_with(Spot::parts) && rest.chars().take(Self::NAME + 1).any(|letter| letter == '/');
        let line = if goes_on { rest.split_once('\n').map_or(rest, |(line, _)| line) } else { "" };
        let steps = line.split_at(Self::way(line, Self::is_on_the_way)).0.matches(BuildTexts::UP).count();
        let (path, after) = line.split_at(Self::way(line, Self::may_be_on_the_way));
        let is_named = move |at: usize| {
            let behind = path.split_at(at).1.strip_prefix('/');
            behind.is_some_and(|said| !said.is_empty() && !said.starts_with(Spot::parts) && !said.starts_with(".."))
        };
        let named: Vec<bool> = path.match_indices(BuildTexts::UP).map(|(at, up)| is_named(at + up.len())).collect();
        let taken = BuildTexts::stepping_up(path.to_string()).skip(1).zip(named).enumerate();
        let counts = taken.filter(move |(step, (_, is_named))| *step < steps || *is_named);
        counts.map(move |(_, (taken, _))| format!("{}{after}", taken.trim_start_matches('/')))
    }

    /// How far a path goes in `line` from its beginning, to the folder it does not go on behind and with it. What is longer than a name is no folder.
    fn way(line: &str, goes_on: impl Fn(&str) -> bool) -> usize {
        let mut end = 0;
        for folder in line.split_inclusive('/') {
            end += folder.len();
            // One letter more is the slash behind it.
            if folder.chars().nth(Self::NAME + 1).is_some() || !goes_on(folder) {
                break;
            }
        }
        end
    }

    /// Whether a path goes on behind `folder` though nothing more is said there: it is a step up or a name, which may have a space in it, or a mark, a dash or a
    /// value where it has none: `-old`, `a,b`, `$X`. One of them beside a space is another word's as a rule.
    fn is_on_the_way(folder: &str) -> bool {
        let folder = folder.trim_end_matches('/');
        let is_of_a_name = |word: &str| {
            word.starts_with(|first| first != '-') && !word.contains(|letter| Spot::parts(letter) || Spot::filled(letter))
        };
        folder.split(' ').all(is_of_a_name) || !folder.contains(char::is_whitespace) && Self::may_be_on_the_way(folder)
    }

    /// Whether a path may go on behind `folder`, whatever marks its name has. Behind a mark another one begins from the root of the machine, a home folder, the
    /// folder the start works in or one nobody says: ` /m`, ` ~/m`, ` ../m`, `:$X/m`.
    fn may_be_on_the_way(folder: &str) -> bool {
        let folder = folder.trim_end_matches('/');
        let name = Self::last(folder, Spot::parts);
        let begins_another = match name {
            "" => !folder.ends_with(Spot::CLOSED),
            "." | ".." | "~" => true,
            _ => name.contains(Spot::filled),
        };
        name.len() == folder.len() || !begins_another
    }

    /// What goes on from each such folder.
    fn behind(&self) -> impl Iterator<Item = &str> {
        self.places.iter().map(|at| self.texts.split_at(*at).1).chain(self.stepped.iter().map(String::as_str))
    }

    /// The names of files said right behind such folders: `$DIR/x.gguf` says one, `$DIR/a/x.gguf` a folder, and a pattern no name. A space parts two words, or is
    /// of the name, and none is of its ending: a word with no dot in it ends no name.
    pub(super) fn files(&self) -> BTreeSet<&str> {
        let is_a_name = |name: &&str| RelPath::ends_as_a_file(name) && !name.contains(Spot::filled);
        let mut files = BTreeSet::new();
        for rest in self.behind() {
            let letters = rest.char_indices().map(|(at, letter)| (at, Some(letter))).chain([(rest.len(), None)]);
            let mut has_a_dot = false;
            for (at, letter) in letters.take(Self::NAME + 1) {
                if letter.is_none_or(Spot::parts) {
                    files.extend(std::mem::take(&mut has_a_dot).then(|| rest.split_at(at).0).filter(is_a_name));
                }
                has_a_dot |= letter == Some('.');
                // It is a folder, or the line ends.
                if matches!(letter, Some('/' | '\n')) {
                    break;
                }
            }
        }
        files
    }

    /// Whether an end of `path` is said right behind such a folder, and goes on from there as `goes_on` takes the two. Two ends of one path may stand there,
    /// for a space parts two words or is of a name: `../Q4 old/Q4/x` says `Q4 old/Q4`, or `Q4` and one more word.
    pub(super) fn say_an_end(&self, path: &str, goes_on: impl Fn(&str, &Spot) -> bool) -> bool {
        // No end of it is said where its last name is not, and most rows of a list stand in none of the texts.
        let is_said = self.texts.contains(RelPath::name(path));
        is_said
            && self.behind().any(|rest| {
                let mut said = BuildTexts::ends(path)
                    .filter_map(|end| Some((end, Spot { before: Self::BEFORE, after: rest.strip_prefix(end)? })));
                said.any(|(end, spot)| goes_on(end, &spot))
            })
    }
}
