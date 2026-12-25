//! A text of a start line as its package writes it (`[start]`, docs/engine-packages.md, #397): the head of the line, a word of a group,
//! or the value of a variable of the start's environment — read into its holes. The grammar is read here once: the format's rules hold a
//! package's line by it (start_rules.rs), and the line's one reader (`StartLine`, runner/start_line.rs, #398) fills the same holes, the
//! text cut into its own letters and its holes (`Piece`).
//!
//! A head and a group's word are shell. They are one command: no operator of the shell outside quotes (`;`, `&`, `|`, `<`, `>`, `(`,
//! `)`), no second command anywhere (`$( )`, a backquote), no comment, no `\` that escapes nothing. A hole stands inside a word
//! (`--model={model}`, `{home}/bin/serve`) and never inside quotes: the caravan quotes a hole's value itself, and in quotes the quotes
//! would be the value's. Braces in quotes that make no hole are letters (`'{"method":"ngram"}'`). A value of the environment is exported
//! in double quotes (`LaunchScript::export_lines`), which keep its quotes and its `\` as letters: there only a second command is refused,
//! and every brace is a hole. `${…}` is the shell's own and no hole.

use super::kind::Kind;
use std::ops::Range;

/// A hole the caravan fills itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::domain::runner) enum CaravanHole {
    /// The model, as the library gives it.
    Model,
    /// The cell's port.
    Port,
    /// The address the cell listens on.
    Host,
    /// The folder of the engine's version in use, `~/engines/<id>/<version>`.
    Home,
    /// The name the cell's model is served by: `MODEL_NAME`, else `ALIAS`; none where the cell says neither.
    Name,
    /// The operator's own words, `EXTRA_ARGS`, each a word of the line; none where the cell says none.
    Extra,
    /// The commands of the aliases a build on values gives a value (#651 step 3), each word a word of the line, where the head says
    /// them: the rest of the head is the line's service part. None where the build gives no alias a value; it stands in the head all the
    /// same, a word of its own, and the words around it stand with it.
    Commands,
}

impl CaravanHole {
    /// Every hole of the caravan's, in the order a refusal names them.
    const ALL: [Self; 7] = [Self::Model, Self::Port, Self::Host, Self::Home, Self::Name, Self::Extra, Self::Commands];

    /// Its word between the braces. A `match`, so a hole added without its word does not compile.
    pub(in crate::domain::runner) fn word(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Port => "port",
            Self::Host => "host",
            Self::Home => "home",
            Self::Name => "name",
            Self::Extra => "extra",
            Self::Commands => "commands",
        }
    }

    fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|hole| hole.word() == word)
    }

    /// Whether the cell may give it no value: then its words leave the line, so it stands in a group alone.
    pub(super) fn may_be_none(self) -> bool {
        matches!(self, Self::Name | Self::Extra)
    }
}

/// A hole of a text: the caravan's, or a config field of the cell's settings (`{FIELD}`, `{FIELD=word}`, `{FIELD=absent|empty}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::domain::runner) enum Hole<'a> {
    /// One the caravan fills itself.
    Caravan(CaravanHole),
    /// A config field, by its name, with the words the hole says for it where the settings lack it or leave it empty (held to their form
    /// here); none where the hole says none.
    Field(&'a str, Option<FieldWords<'a>>),
}

/// The words a field's hole says where the cell's settings do not give the field a value: `{FIELD=word}` says one word for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::domain::runner) struct FieldWords<'a> {
    /// For a field the settings lack.
    pub(in crate::domain::runner) absent: &'a str,
    /// For a field they leave empty.
    pub(in crate::domain::runner) empty: &'a str,
}

/// A part of a text: its own letters, as the package wrote them, or a hole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::domain::runner) enum Piece<'a> {
    /// Letters of the text.
    Letters(&'a str),
    /// A hole, its braces taken out.
    Hole(Hole<'a>),
}

impl<'a> Hole<'a> {
    /// The hole `said` between the braces, or why it is none.
    fn read(said: &'a str) -> Result<Self, String> {
        if let Some(hole) = CaravanHole::of(said) {
            return Ok(Self::Caravan(hole));
        }
        let (name, words) = said.split_once('=').map_or((said, None), |(name, words)| (name, Some(words)));
        if !Kind::Env.holds(name) {
            let caravan: Vec<&str> = CaravanHole::ALL.iter().map(|hole| hole.word()).collect();
            return Err(format!(
                "{{{said}}} is no hole the caravan fills: {}, or a config field: {{FIELD}}, {{FIELD=word}}, {{FIELD=absent|empty}}",
                caravan.join(", ")
            ));
        }
        let Some(words) = words else { return Ok(Self::Field(name, None)) };
        let (absent, empty) = words.split_once('|').unwrap_or((words, words));
        if ![absent, empty].into_iter().all(Self::is_word) {
            return Err(format!(
                "{{{said}}}: the word for an absent or an empty field is one word, without a space, a quote, a brace, |, \\ or $"
            ));
        }
        Ok(Self::Field(name, Some(FieldWords { absent, empty })))
    }

    /// A word a hole says for its field: the line's own letters, which the caravan quotes as they are.
    fn is_word(word: &str) -> bool {
        !word.is_empty() && !word.chars().any(|letter| letter.is_whitespace() || "'\"{}|\\$".contains(letter))
    }
}

/// How a text is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// As shell: the head of a line, a word of a group.
    Shell,
    /// As the value of an exported variable.
    Value,
}

/// Where the reading of shell stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quote {
    /// Outside quotes.
    None,
    /// Inside `'…'`, where every letter is a letter.
    Single,
    /// Inside `"…"`, where `$` and a backquote still expand.
    Double,
}

/// The reading of one text: where it stands, and the holes found so far, each with the span of its braces.
pub(in crate::domain::runner) struct StartText<'a> {
    text: &'a str,
    reading: Reading,
    quote: Quote,
    holes: Vec<(Range<usize>, Hole<'a>)>,
}

impl<'a> StartText<'a> {
    /// The holes of `text` read as shell — the head of a line or a word of a group —, in their order; or what in it a start cannot run.
    pub(super) fn shell(text: &'a str) -> Result<Vec<Hole<'a>>, String> {
        Ok(Self::of(text, Reading::Shell).read()?.into_iter().map(|(_, hole)| hole).collect())
    }

    /// The holes of `text` read as the value of a variable of the start's environment, in their order; or what in it a start cannot run.
    pub(super) fn value(text: &'a str) -> Result<Vec<Hole<'a>>, String> {
        Ok(Self::of(text, Reading::Value).read()?.into_iter().map(|(_, hole)| hole).collect())
    }

    /// `text` read as shell, cut into its letters and its holes, in their order: what the line's reader fills (`StartLine`).
    pub(in crate::domain::runner) fn shell_pieces(text: &'a str) -> Result<Vec<Piece<'a>>, String> {
        let spans = Self::of(text, Reading::Shell).read()?;
        Ok(Self::cut(text, spans))
    }

    /// `text` read as the value of a variable, cut into its letters and its holes, in their order.
    pub(in crate::domain::runner) fn value_pieces(text: &'a str) -> Result<Vec<Piece<'a>>, String> {
        let spans = Self::of(text, Reading::Value).read()?;
        Ok(Self::cut(text, spans))
    }

    fn of(text: &'a str, reading: Reading) -> Self {
        Self { text, reading, quote: Quote::None, holes: Vec::new() }
    }

    /// The letters between the holes of `spans` and the holes themselves, in the text's order; no empty letters.
    fn cut(text: &'a str, spans: Vec<(Range<usize>, Hole<'a>)>) -> Vec<Piece<'a>> {
        let mut pieces = Vec::new();
        let mut at = 0;
        for (span, hole) in spans {
            pieces.extend(text.get(at..span.start).filter(|letters| !letters.is_empty()).map(Piece::Letters));
            pieces.push(Piece::Hole(hole));
            at = span.end;
        }
        pieces.extend(text.get(at..).filter(|letters| !letters.is_empty()).map(Piece::Letters));
        pieces
    }

    fn read(mut self) -> Result<Vec<(Range<usize>, Hole<'a>)>, String> {
        let mut at = 0;
        while let Some(letter) = self.rest(at).chars().next() {
            at = self.step(at, letter)?;
        }
        match self.quote {
            Quote::None => Ok(self.holes),
            Quote::Single => Err(format!("a ' that is not closed: {}", self.text)),
            Quote::Double => Err(format!("a \" that is not closed: {}", self.text)),
        }
    }

    /// The text from `at` on; nothing past its end.
    fn rest(&self, at: usize) -> &'a str {
        self.text.get(at..).unwrap_or("")
    }

    /// Reads the letter `letter` at `at`, and says where the next one is.
    fn step(&mut self, at: usize, letter: char) -> Result<usize, String> {
        let next = at + letter.len_utf8();
        match (self.reading, self.quote, letter) {
            (_, Quote::Single, '\'') | (_, Quote::Double, '"') => {
                self.quote = Quote::None;
                Ok(next)
            }
            (_, Quote::Single | Quote::Double, '{') => self.quoted_brace(next),
            (_, Quote::Single, _) => Ok(next),
            (_, _, '`') => Err(format!("a backquote runs a second command: the start is one command: {}", self.text)),
            (_, _, '$') => self.dollar(next),
            (_, _, '{') => self.hole(next),
            (Reading::Value, _, _) => Ok(next),
            // In double quotes a `\` keeps the letter after it; one at the end leaves the quote open, which the end refuses.
            (_, Quote::Double, '\\') => Ok(self.escaped(next).unwrap_or(next)),
            (_, Quote::Double, _) => Ok(next),
            (_, Quote::None, '\'') => self.open(Quote::Single, next),
            (_, Quote::None, '"') => self.open(Quote::Double, next),
            (_, Quote::None, '\\') => self.escaped(next).ok_or_else(|| {
                format!("a \\ at the end escapes nothing of its own, and would join the next word to it: {}", self.text)
            }),
            (_, Quote::None, '#') if self.starts_word(at) => {
                Err(format!("# begins a comment there, and the words after it would be lost: {}", self.text))
            }
            (_, Quote::None, ';' | '&' | '|' | '<' | '>' | '(' | ')') => {
                Err(format!("{letter} is the shell's: the start is one command, with no operator: {}", self.text))
            }
            (_, Quote::None, _) => Ok(next),
        }
    }

    fn open(&mut self, quote: Quote, next: usize) -> Result<usize, String> {
        self.quote = quote;
        Ok(next)
    }

    /// Where the letter a `\` keeps, at `next`, ends; none at the text's end, where it keeps nothing.
    fn escaped(&self, next: usize) -> Option<usize> {
        self.rest(next).chars().next().map(|kept| next + kept.len_utf8())
    }

    /// Whether the letter at `at` begins a word: the text's first, or one after a space.
    fn starts_word(&self, at: usize) -> bool {
        self.text.get(..at).and_then(|before| before.chars().last()).is_none_or(char::is_whitespace)
    }

    /// `$(` runs a second command; `${…}` is the shell's own, read to its closing brace; any other `$` is a variable's.
    fn dollar(&self, next: usize) -> Result<usize, String> {
        let rest = self.rest(next);
        if rest.starts_with('(') {
            return Err(format!("$( ) runs a second command: the start is one command: {}", self.text));
        }
        if !rest.starts_with('{') {
            return Ok(next);
        }
        let mut depth = 0_usize;
        for (offset, letter) in rest.char_indices() {
            match letter {
                '{' => depth += 1,
                '}' if depth == 1 => return Ok(next + offset + 1),
                '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        Err(format!("a ${{ that is not closed: {}", self.text))
    }

    /// The hole that the brace before `next` opens, outside quotes: every brace there is one. Its span runs from that brace through its
    /// closing one.
    fn hole(&mut self, next: usize) -> Result<usize, String> {
        let (said, _) = self.rest(next).split_once('}').ok_or_else(|| format!("a {{ that is not closed: {}", self.text))?;
        let end = next + said.len() + 1;
        self.holes.push((next.saturating_sub(1)..end, Hole::read(said)?));
        Ok(end)
    }

    /// A brace inside quotes: a letter of the text, unless it opens a hole, which stands in no quotes.
    fn quoted_brace(&self, next: usize) -> Result<usize, String> {
        match self.rest(next).split_once('}') {
            Some((said, _)) if Hole::read(said).is_ok() => Err(format!(
                "{{{said}}} stands in quotes: the caravan quotes a hole's value itself, and in quotes the quotes would be the value's"
            )),
            _ => Ok(next),
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test may stop where it found something wrong")]

    use super::*;

    const MODEL: Hole<'static> = Hole::Caravan(CaravanHole::Model);

    #[test]
    fn a_hole_stands_inside_a_word_and_the_shell_keeps_its_own_braces() {
        assert_eq!(StartText::shell("--model={model}").unwrap(), [MODEL]);
        assert_eq!(StartText::shell("{home}/bin/serve").unwrap(), [Hole::Caravan(CaravanHole::Home)]);
        assert_eq!(StartText::shell("${CACHE:-${HOME}/{x}}/{model}").unwrap(), [MODEL], "a parameter of the shell, braces in it");
        let window = Hole::Field("CTX_SIZE", Some(FieldWords { absent: "32768", empty: "0" }));
        assert_eq!(StartText::shell("{CTX_SIZE=32768|0}").unwrap(), [window], "| in a hole is no pipe");
        let one = FieldWords { absent: "auto", empty: "auto" };
        assert_eq!(StartText::shell("{KV=auto}").unwrap(), [Hole::Field("KV", Some(one))], "one word for both");
        assert_eq!(StartText::shell("{KV}").unwrap(), [Hole::Field("KV", None)], "negative: no word said, none made up");
        assert!(StartText::shell("${CACHE").unwrap_err().contains("not closed"), "negative: a parameter left open");
        assert!(StartText::shell("{model").unwrap_err().contains("not closed"), "negative: a hole left open");
    }

    #[test]
    fn a_letter_the_shell_would_read_otherwise_is_a_letter_only_where_it_is_kept() {
        for kept in [r"a\;b", "'a;b'", "\"a|b\"", "a#b", "'$(x)'", "\"$HOME\""] {
            assert_eq!(StartText::shell(kept), Ok(Vec::new()), "{kept}");
        }
        for second in ["a;b", "a\\", "#a", "\"$(x)\"", "\"`x`\"", "(a)"] {
            assert!(StartText::shell(second).is_err(), "negative: {second}");
        }
    }

    #[test]
    fn braces_in_quotes_are_letters_unless_they_make_a_hole() {
        assert_eq!(StartText::shell("'{\"method\":\"ngram\"}'"), Ok(Vec::new()), "a JSON argument");
        assert!(StartText::shell("'{model}'").unwrap_err().contains("stands in quotes"), "negative: a hole in quotes");
        assert!(StartText::shell("\"{CTX_SIZE=0}\"").unwrap_err().contains("stands in quotes"), "negative: a field's hole too");
    }

    #[test]
    fn a_value_keeps_its_quotes_and_runs_no_second_command() {
        assert_eq!(StartText::value("'{model}';|>").unwrap(), [MODEL], "export keeps the quotes and the operators as letters");
        for second in ["$(id)", "`id`"] {
            assert!(StartText::value(second).is_err(), "negative: {second}");
        }
        assert!(StartText::value("{\"a\":1}").is_err(), "negative: every brace of a value is a hole");
    }

    /// The line's reader fills what the grammar cut (#398): the letters around the holes as the package wrote them, the holes in
    /// their places — inside a word too —, nothing lost and nothing doubled, and a brace of the shell's own kept with its letters.
    #[test]
    fn a_text_is_cut_into_its_letters_and_its_holes_in_their_order() {
        let pieces = StartText::shell_pieces("--model={model} ${HOME}/{home}/bin '{\"a\":1}'").unwrap();
        assert_eq!(
            pieces,
            [
                Piece::Letters("--model="),
                Piece::Hole(MODEL),
                Piece::Letters(" ${HOME}/"),
                Piece::Hole(Hole::Caravan(CaravanHole::Home)),
                Piece::Letters("/bin '{\"a\":1}'"),
            ]
        );
        assert_eq!(StartText::shell_pieces("{port}").unwrap(), [Piece::Hole(Hole::Caravan(CaravanHole::Port))], "a hole alone");
        assert_eq!(StartText::shell_pieces("serve").unwrap(), [Piece::Letters("serve")], "no hole: the text whole");
        assert_eq!(StartText::value_pieces("{home}/lib:$X").unwrap()[1], Piece::Letters("/lib:$X"), "a value's letters");
        assert!(StartText::shell_pieces("a;b").is_err(), "negative: what the grammar refuses is cut into nothing");
    }

    #[test]
    fn a_hole_says_a_word_for_its_field_or_none() {
        for said in ["{X=}", "{X=|0}", "{X=a b}", "{X=a|b|c}", "{X=$HOME}"] {
            assert!(StartText::shell(said).unwrap_err().contains("one word"), "negative: {said}");
        }
        assert!(StartText::shell("{gpu}").unwrap_err().contains("no hole the caravan fills"), "negative: a word of none");
    }
}
