//! The files a refusal speaks of: their kind, and how many of them its provider takes.
//!
//! OpenCode reads both out of the words, leaves as many in the conversation and asks again (`packages/core/src/session/media-limit.ts`). It knows four kinds, a
//! number before one of them, and a number after a maximum. Claude Code knows «too much media» alone (issue #772).

use super::words::OwnWords;

/// One kind of files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Kind {
    files: &'static str,
    /// What providers call one of them, in small letters.
    names: &'static [&'static str],
    code: &'static str,
}

impl Kind {
    const ALL: [Self; 4] = [
        Self { files: "images", names: &["image"], code: "too_many_images" },
        Self { files: "PDFs", names: &["pdf", "document"], code: "too_many_pdfs" },
        Self { files: "videos", names: &["video"], code: "too_many_videos" },
        Self { files: "audios", names: &["audio"], code: "too_many_audios" },
    ];

    fn is_named_in(&self, words: &str) -> bool {
        words.split(|letter: char| !letter.is_alphanumeric()).any(|word| self.names.contains(&word.trim_end_matches('s')))
    }
}

/// The files of one refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Files {
    /// None when the words name several, or none.
    kind: Option<Kind>,
    /// How many the provider takes.
    most: Option<u32>,
    /// In what it takes so many.
    each: &'static str,
}

impl Files {
    pub(super) const CODES: [&'static str; 4] = {
        let [images, pdfs, videos, audios] = Kind::ALL;
        [images.code, pdfs.code, videos.code, audios.code]
    };

    /// What one file is called in a phrase of a provider.
    pub(super) fn names() -> impl Iterator<Item = &'static str> {
        Kind::ALL.into_iter().flat_map(|kind| kind.names).copied().chain(["media file"])
    }

    pub(super) fn of(own: &OwnWords) -> Self {
        let own = own.in_small_letters();
        let mut named = Kind::ALL.into_iter().filter(|kind| own.iter().any(|words| kind.is_named_in(words)));
        let kind = named.next().filter(|_| named.next().is_none());
        let most = own.iter().filter_map(|words| Self::most(words)).min();
        let each = ["per turn", "per message"].into_iter().find(|each| own.iter().any(|words| words.contains(each)));
        // absent-ok: a limit is one of a request unless its provider says otherwise.
        Self { kind, most, each: each.unwrap_or("in one request") }
    }

    /// The smallest number that a word of a limit leads to: `35 > 30`, `limit: 101 (max: 100)`, `maximum number of images (50)`. Beside it stands how many were
    /// sent, which is always more, and a number of bytes, of pages or of hours is none of files.
    fn most(words: &str) -> Option<u32> {
        /// So many words may stand between the two.
        const BETWEEN: usize = 4;
        const OF_ANOTHER: [&str; 13] =
            ["page", "token", "pixel", "px", "byte", "kb", "mb", "mib", "gb", "second", "minute", "hour", "day"];
        fn bare(word: &str) -> &str {
            word.trim_matches(|letter: char| letter.is_ascii_punctuation())
        }
        let is_of_another = |word: &str| OF_ANOTHER.contains(&bare(word).trim_end_matches('s'));
        // How many words ago the word of a limit was, and the word just before.
        let (mut most, mut since, mut before) = (None, None, "");
        let mut words = words.split_whitespace().peekable();
        while let Some(word) = words.next() {
            let number: Option<u32> = if bare(word) == "one" && since == Some(0) { Some(1) } else { bare(word).parse().ok() };
            if since.is_some() && !words.peek().is_some_and(|next| is_of_another(next)) {
                most = most.into_iter().chain(number).min();
            }
            since = match word {
                _ if number.is_some() || word.ends_with(['.', ';']) || is_of_another(word) => None,
                ">" | "most" | "limit" => Some(0),
                "include" if before == "may" => Some(0),
                _ if bare(word).starts_with("max") => Some(0),
                _ => since.map(|words| words + 1).filter(|words| *words <= BETWEEN),
            };
            before = word;
        }
        most
    }

    /// The code of a refusal over too many of them.
    pub(super) fn code(&self) -> Option<&'static str> {
        self.kind.map(|kind| kind.code)
    }

    /// The words of such a refusal `by` a provider.
    pub(super) fn too_many(&self, by: &str) -> String {
        let (files, too_many, at_most) = match self.kind {
            Some(kind) => (kind.files, kind.files, "at most"),
            None => ("media files", "media files (too much media)", "a maximum of"),
        };
        let takes = match self.most {
            Some(1) => format!(": it takes {at_most} 1 {} {}.", files.trim_end_matches('s'), self.each),
            Some(most) => format!(": it takes {at_most} {most} {files} {}.", self.each),
            None => ". Send fewer in one request.".to_string(),
        };
        format!("The request holds too many {too_many} for the {by}{takes}")
    }
}
