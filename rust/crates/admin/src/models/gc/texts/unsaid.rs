//! What a text says behind a folder nobody says: the one above, a variable, a command, a pattern. Which folder that is nobody here knows, and the path from
//! it is the end of some path of the library (#768). A step up in such a path is taken as in any other (#763): `$SHELF/maker/x/../Q4` says `maker/Q4`.

use super::BuildTexts;
use super::spot::Spot;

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

    /// Of `texts`, each as `BuildTexts::plain` writes it.
    pub(super) fn of(texts: &[String]) -> Self {
        let texts = texts.join("\n");
        let mut places = Self::places_in(&texts);
        // From a step up nothing goes on but the next one, and behind that is a place of its own.
        places.retain(|at| !texts.split_at(*at).1.starts_with(".."));
        let stepped = places.iter().flat_map(|at| Self::steps_taken(texts.split_at(*at).1)).collect();
        Self { texts, places, stepped }
    }

    /// Where a path goes on from such a folder: after its slash, or right after a value, `${SHELF}Model`. A step up out of a folder said by its name leads to
    /// no such place: the text with that step taken says where (`BuildTexts::stepping_up`). Nor is the folder the start works in one: the build's words say it
    /// themselves (`Field::WORKDIR`, `cd`) and hold all of it, and `./serve` is a program there.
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

    /// What is said in `folder` after the last letter that `parts` it.
    fn last(folder: &str, parts: fn(char) -> bool) -> &str {
        folder.rsplit(parts).next().unwrap_or(folder)
    }

    /// `rest`, what goes on from such a folder, to the end of its line, with one more step up of its path taken each time. A step above its beginning leads to
    /// another folder nobody says. All of them, and not the last alone: a space parts two words or is of a name, so the last step may be another word's.
    fn steps_taken(rest: &str) -> impl Iterator<Item = String> {
        let line = rest.split_once('\n').map_or(rest, |(line, _)| line);
        let mut end = 0;
        for folder in line.split_inclusive('/') {
            end += folder.len();
            if !Self::is_on_the_way(folder) {
                break;
            }
        }
        let (path, after) = line.split_at(end);
        BuildTexts::stepping_up(path.to_string()).skip(1).map(move |taken| format!("{}{after}", taken.trim_start_matches('/')))
    }

    /// Whether a path goes on behind `folder`: it is a step up or a name, which may have a space in it. A flag, a mark and a folder nobody says are no part
    /// of one.
    fn is_on_the_way(folder: &str) -> bool {
        let is_of_a_name = |word: &str| {
            word.starts_with(|first| first != '-') && !word.contains(|letter| Spot::parts(letter) || Spot::filled(letter))
        };
        folder.trim_end_matches('/').split(' ').all(is_of_a_name)
    }

    /// Whether an end of `path` is said right behind such a folder, and goes on from there as `goes_on` takes the two. Two ends of one path may stand there,
    /// for a space parts two words or is of a name: `../Q4 old/Q4/x` says `Q4 old/Q4`, or `Q4` and one more word.
    pub(super) fn say_an_end(&self, path: &str, goes_on: impl Fn(&str, &Spot) -> bool) -> bool {
        let mut behind = self.places.iter().map(|at| self.texts.split_at(*at).1).chain(self.stepped.iter().map(String::as_str));
        behind.any(|rest| {
            let mut said = BuildTexts::ends(path)
                .filter_map(|end| Some((end, Spot { before: Self::BEFORE, after: rest.strip_prefix(end)? })));
            said.any(|(end, spot)| goes_on(end, &spot))
        })
    }
}
