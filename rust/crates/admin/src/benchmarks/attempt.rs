//! The last time something outside was asked for, and what came of it: the one rule of when the benchmarks page asks a source, or a model's
//! card, again (#776).

/// The last time.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Attempt {
    /// It was not asked for yet.
    #[default]
    Never,
    /// It came, at this time.
    Came(f64),
    /// It did not come; it was asked for at this time.
    Failed(f64),
}

impl Attempt {
    /// What came stands for this long.
    pub const STANDS: f64 = 12.0 * 3600.0;
    /// What did not come is left alone for this long by a page that only opens.
    pub const PAUSE: f64 = 600.0;

    /// Whether what came still stands: a reading under way does not ask for it again.
    pub fn stands(self, now: f64) -> bool {
        matches!(self, Self::Came(at) if now - at <= Self::STANDS)
    }

    /// Whether a page that opens has it asked for: it was never asked for, no longer stands, or did not come and was left alone long enough.
    pub fn due(self, now: f64) -> bool {
        match self {
            Self::Never => true,
            Self::Came(_) => !self.stands(now),
            Self::Failed(at) => now - at >= Self::PAUSE,
        }
    }

    /// The time from which a page that opens has it asked for.
    pub fn again(self, now: f64) -> f64 {
        match self {
            Self::Never => now,
            Self::Came(at) => at + Self::STANDS,
            Self::Failed(at) => at + Self::PAUSE,
        }
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use super::Attempt;

    #[test]
    fn what_came_stands_twelve_hours_and_what_did_not_is_left_alone_ten_minutes() {
        assert!(Attempt::Never.due(0.0) && !Attempt::Never.stands(0.0));
        let came = Attempt::Came(1000.0);
        assert!(came.stands(1000.0 + 43_200.0) && !came.due(1000.0 + 43_200.0));
        assert!(!came.stands(1000.0 + 43_201.0) && came.due(1000.0 + 43_201.0));
        let failed = Attempt::Failed(1000.0);
        assert!(!failed.due(1060.0) && !failed.due(1599.0) && failed.due(1600.0));
        assert!(!failed.stands(1000.0), "what did not come does not stand: a reading under way asks for it");
        assert_eq!([Attempt::Never, came, failed].map(|last| last.again(1500.0)), [1500.0, 44_200.0, 1600.0]);
    }
}
