//! The command after placeholder expansion and the origin of its words.

use super::{AppError, Coerce, LineSource, LineUnit, ShellSplit, ShellWord};
use std::ops::Range;

/// An engine ID's own line with its placeholders filled: the text the start runs, and where in it each word stands that the caravan put there
/// for `{commands}` and `{extra}`. The start needs the text alone; the line block asks whose each word is.
#[derive(Default)]
pub(super) struct FilledLine {
    pub(super) text: String,
    words: Vec<(Range<usize>, LineSource)>,
}

impl FilledLine {
    /// The line's own letters.
    pub(super) fn put(&mut self, piece: &str) {
        self.text.push_str(piece);
    }

    /// The words of `units`, each quoted where a shell needs it.
    pub(super) fn put_words(&mut self, units: &[LineUnit]) {
        for (at, (source, word)) in units.iter().flat_map(|unit| unit.words.iter().map(|word| (&unit.source, word))).enumerate() {
            if at > 0 {
                self.text.push(' ');
            }
            let start = self.text.len();
            self.text.push_str(&ShellWord::quote(word));
            self.words.push((start..self.text.len(), source.clone()));
        }
    }

    /// The line without the space an empty placeholder leaves at its ends.
    pub(super) fn stripped(mut self) -> Self {
        let text = Coerce::strip(&self.text).to_string();
        let cut = self.text.find(&text).unwrap_or(0); // absent-ok: the text without its ends stands in the text.
        for (span, _) in &mut self.words {
            *span = span.start.saturating_sub(cut)..span.end.saturating_sub(cut);
        }
        Self { text, words: self.words }
    }

    /// The words as a shell reads them, each with its source. A word glued to the line's own letters (`--set={commands}`) is the line's: nobody
    /// but the line made it.
    pub(super) fn sourced(&self) -> Result<Vec<(String, LineSource)>, AppError> {
        let mut out = Vec::new();
        ShellSplit::scan(&self.text, |word, span| {
            let said = self.words.iter().find(|(place, _)| *place == span).map(|(_, source)| source.clone());
            out.push((word, said.unwrap_or(LineSource::Service)));
        })
        .map_err(AppError::new)?;
        Ok(out)
    }
}
