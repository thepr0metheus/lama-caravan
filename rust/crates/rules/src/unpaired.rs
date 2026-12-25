//! What a machine may do with a copy of a model that has no pair in the library: the library holds another file under its name, or none at all
//! (issue #763). The machine cannot tell by itself: only the controller sees every library and every saved assembly. It says one of these
//! words, and the machine goes by it. Where it says nothing — a controller of before, a refusal, no answer — the copy stays.

/// The controller's word on such a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpaired {
    /// It goes before the copies that have their pair, once room is needed.
    GoesFirst,
    /// It would, but the controller lets no such copy go: the machine shows it, and leaves it. This controller says it of none. One of a release
    /// before it does, so a machine and a page know the word.
    Waits,
    /// It stays: a saved assembly reads it, and no library has the file by its path.
    Needed,
    /// It stays: a file of its name and size lies in another folder of a library. Of a copy of many files it says less than one that is lost.
    Moved,
    /// It stays: the controller cannot tell.
    Unknown,
}

impl Unpaired {
    /// The parameter by which a machine asks: the bytes of the copy it holds. Without it a file is asked for, and answered as ever.
    pub const COPY_BYTES: &'static str = "copyBytes";
    /// The field of the head of an answer with a file: what a copy of other bytes than the file's may do.
    pub const HEAD: &'static str = "X-Caravan-Unpaired";
    /// Beside it, of any file: `YES` when it has lain in the library as it is for long enough, `NO` when it was written a while ago and may be written still. A controller of before does not say it.
    pub const AT_REST: &'static str = "X-Caravan-At-Rest";
    /// Beside it, `YES` alone, of a small file that has no header to prove itself whole by: as far as can be told it is whole, and it lies at rest. A start brings such a file in place of a copy of
    /// another length, and a clearing lets the copy go, but not when the file is only the beginning of the copy: it was cut short then, and the machine alone can see that. Making room does not go by
    /// it.
    pub const SETTLED: &'static str = "X-Caravan-Settled";
    /// The word of both.
    pub const YES: &'static str = "yes";
    /// The other one.
    pub const NO: &'static str = "no";
    /// The parameter, with any value, of whoever asks only whether the copy has its pair: a copy that no library has a file for stays then, and nobody has to find out what may become of it. That
    /// takes a controller seconds, for it reads every library to its end. One of before does not know the parameter, and answers as ever.
    pub const PAIR_ONLY: &'static str = "pairOnly";
    /// The field of the body of an answer without one: what the copy may do.
    pub const FIELD: &'static str = "unpaired";
    /// The field beside it: the assemblies the copy stays for, each "host:cell".
    pub const NEEDED_BY: &'static str = "neededBy";
    const ALL: [Self; 5] = [Self::GoesFirst, Self::Waits, Self::Needed, Self::Moved, Self::Unknown];

    /// The word.
    pub const fn word(self) -> &'static str {
        match self {
            Self::GoesFirst => "goes-first",
            Self::Waits => "waits",
            Self::Needed => "needed",
            Self::Moved => "moved",
            Self::Unknown => "unknown",
        }
    }

    /// What `word` says; a word of a later controller's is none this program may act on.
    pub fn read(word: &str) -> Self {
        Self::ALL.into_iter().find(|said| said.word() == word).unwrap_or(Self::Unknown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_read_back_and_one_nobody_knows_lets_nothing_go() {
        for said in Unpaired::ALL {
            assert_eq!(Unpaired::read(said.word()), said);
        }
        for unknown in ["", "Goes-First", "goes", "gone"] {
            assert_eq!(Unpaired::read(unknown), Unpaired::Unknown, "{unknown:?}");
        }
    }
}
