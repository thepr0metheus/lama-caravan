//! Whether the caravan may keep a copy of an engine's version on its NAS (#225): read off the licence the engine's package says,
//! `license.spdx`, by its SPDX expression — not by a field of its own.
//!
//! Why a rule and not a field: the licence is said once already, shown before an install and agreed to there; a second field saying what
//! that licence allows would be a second fact about it, free to contradict the first. And a field a package may leave out reads its
//! absence as permission: a proprietary engine whose package says nothing would be copied. Here what is not known keeps no copy — a
//! licence of the author's own (`LicenseRef-…`), an id this table does not name, an expression that does not read.
//!
//! The table (`KEEPS`) names the free and open-source licences, each of which lets anyone keep and hand on copies (the Open Source
//! Definition's first criterion, the FSF's freedom 2). `OR` keeps a copy when one side does (the person may choose either), `AND` when
//! both do, `WITH` an exception as its licence does (an exception only adds permissions). The cases: contract/engine_copy_licence.json.

/// Why a copy is not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyWhy {
    /// A licence of the author's own (`LicenseRef-…`, `DocumentRef-…`): what it allows is the author's text, which the caravan does not read.
    Own,
    /// An id the table does not name.
    Unknown,
    /// An expression that does not read as SPDX.
    Unread,
}

impl CopyWhy {
    /// Its word, as the page and the cases name it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Unknown => "unknown",
            Self::Unread => "unread",
        }
    }
}

/// A copy refused: by which licence, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyRefusal {
    /// The licence id that keeps no copy; the whole expression when it does not read.
    pub id: String,
    /// Why.
    pub why: CopyWhy,
}

impl std::fmt::Display for CopyRefusal {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.why {
            CopyWhy::Own => write!(
                out,
                "{} is the author's own licence: the caravan cannot read whether it lets a copy be kept, so it keeps none",
                self.id
            ),
            CopyWhy::Unknown => write!(out, "{} is none of the licences the caravan knows to let a copy be kept", self.id),
            CopyWhy::Unread => write!(out, "{:?} is no licence expression the caravan reads", self.id),
        }
    }
}

/// The rule.
pub struct CopyLicence;

impl CopyLicence {
    /// The licences that let a copy be kept and handed on: the free and open-source ones the caravan knows, with SPDX's deprecated ids of
    /// the GNU licences, which packages still say. Matched without regard to case, as SPDX matches ids.
    pub const KEEPS: [&'static str; 34] = [
        "MIT",
        "MIT-0",
        "Apache-2.0",
        "BSD-2-Clause",
        "BSD-3-Clause",
        "BSD-3-Clause-Clear",
        "0BSD",
        "ISC",
        "Zlib",
        "Unlicense",
        "CC0-1.0",
        "BSL-1.0",
        "MPL-2.0",
        "EPL-2.0",
        "Artistic-2.0",
        "PSF-2.0",
        "Python-2.0",
        "NCSA",
        "UPL-1.0",
        "LGPL-2.1-only",
        "LGPL-2.1-or-later",
        "LGPL-3.0-only",
        "LGPL-3.0-or-later",
        "GPL-2.0-only",
        "GPL-2.0-or-later",
        "GPL-3.0-only",
        "GPL-3.0-or-later",
        "AGPL-3.0-only",
        "AGPL-3.0-or-later",
        "GPL-2.0",
        "GPL-3.0",
        "LGPL-2.1",
        "LGPL-3.0",
        "AGPL-3.0",
    ];

    /// Whether a copy of an engine under `spdx` may be kept; the licence that forbids it and why, when not.
    pub fn judge(spdx: &str) -> Result<(), CopyRefusal> {
        let unread = || CopyRefusal { id: spdx.to_string(), why: CopyWhy::Unread };
        let tokens = Self::tokens(spdx);
        let mut reading = Reading { tokens: &tokens, at: 0 };
        let verdict = reading.or().ok_or_else(unread)?;
        if reading.at != tokens.len() {
            return Err(unread());
        }
        verdict
    }

    /// Words and brackets, each a token: `(MIT OR Apache-2.0)` is five.
    fn tokens(spdx: &str) -> Vec<&str> {
        let mut out = Vec::new();
        for word in spdx.split_whitespace() {
            let mut rest = word;
            while let Some(stripped) = rest.strip_prefix('(') {
                out.push("(");
                rest = stripped;
            }
            let closing = rest.len() - rest.trim_end_matches(')').len();
            let (body, brackets) = rest.split_at(rest.len() - closing);
            if !body.is_empty() {
                out.push(body);
            }
            out.extend(std::iter::repeat_n(")", brackets.len()));
        }
        out
    }

    /// The verdict of one licence id. `+` (SPDX's «or later» of before) is the licence it follows.
    fn id(id: &str) -> Result<(), CopyRefusal> {
        let bare = id.strip_suffix('+').unwrap_or(id);
        let low = bare.to_ascii_lowercase();
        if low.starts_with("licenseref-") || low.starts_with("documentref-") {
            return Err(CopyRefusal { id: id.to_string(), why: CopyWhy::Own });
        }
        if Self::KEEPS.iter().any(|kept| kept.eq_ignore_ascii_case(bare)) {
            Ok(())
        } else {
            Err(CopyRefusal { id: id.to_string(), why: CopyWhy::Unknown })
        }
    }
}

/// One expression read token by token. Each reading answers `None` when the tokens are no expression there, else the verdict of what it
/// read.
struct Reading<'a> {
    tokens: &'a [&'a str],
    at: usize,
}

impl Reading<'_> {
    fn next_is(&self, word: &str) -> bool {
        self.tokens.get(self.at) == Some(&word)
    }

    /// `a OR b OR …`: kept when one side keeps it; refused by the first side's reason when none does.
    fn or(&mut self) -> Option<Result<(), CopyRefusal>> {
        let mut verdict = self.and()?;
        while self.next_is("OR") {
            self.at += 1;
            let other = self.and()?;
            if verdict.is_err() && other.is_ok() {
                verdict = other;
            }
        }
        Some(verdict)
    }

    /// `a AND b AND …`: kept when every side keeps it; refused by the first that does not.
    fn and(&mut self) -> Option<Result<(), CopyRefusal>> {
        let mut verdict = self.with()?;
        while self.next_is("AND") {
            self.at += 1;
            let other = self.with()?;
            verdict = verdict.and(other);
        }
        Some(verdict)
    }

    /// `licence WITH exception`, as its licence: an exception only adds permissions.
    fn with(&mut self) -> Option<Result<(), CopyRefusal>> {
        let verdict = self.atom()?;
        if self.next_is("WITH") {
            self.at += 1;
            if !self.tokens.get(self.at).is_some_and(|word| Self::is_id(word)) {
                return None;
            }
            self.at += 1;
        }
        Some(verdict)
    }

    /// A bracketed expression, or one licence id.
    fn atom(&mut self) -> Option<Result<(), CopyRefusal>> {
        if self.next_is("(") {
            self.at += 1;
            let verdict = self.or()?;
            if !self.next_is(")") {
                return None;
            }
            self.at += 1;
            return Some(verdict);
        }
        let id = *self.tokens.get(self.at).filter(|word| Self::is_id(word))?;
        self.at += 1;
        Some(CopyLicence::id(id))
    }

    /// Whether `word` is a licence id's form: letters, digits, `.`, `-`, `:` (`DocumentRef-…:LicenseRef-…`), and `+` at its end; no
    /// operator.
    fn is_id(word: &str) -> bool {
        let bare = word.strip_suffix('+').unwrap_or(word);
        !bare.is_empty()
            && !matches!(word, "AND" | "OR" | "WITH" | "(" | ")")
            && bare.chars().all(|letter| letter.is_ascii_alphanumeric() || ".-:".contains(letter))
    }
}
