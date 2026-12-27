//! The last time something outside was asked for, and what came of it: the one rule of when the benchmarks page asks a source, or a model's
//! card, again (#776). A time later than now is of a clock put back since: it does not say how long ago that was, and stands for nothing (#787).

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
        matches!(self, Self::Came(at) if (0.0..=Self::STANDS).contains(&(now - at)))
    }

    /// Whether a page that opens has it asked for: it was never asked for, no longer stands, or did not come and was left alone long enough.
    pub fn due(self, now: f64) -> bool {
        match self {
            Self::Never => true,
            Self::Came(_) => !self.stands(now),
            Self::Failed(at) => !(0.0..Self::PAUSE).contains(&(now - at)),
        }
    }

    /// The time from which a page that opens has it asked for.
    pub fn again(self, now: f64) -> f64 {
        match self {
            Self::Came(at) if at <= now => at + Self::STANDS,
            Self::Failed(at) if at <= now => at + Self::PAUSE,
            Self::Never | Self::Came(_) | Self::Failed(_) => now,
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

    /// The clock ran ahead as it was asked for, and somebody put it right since.
    #[test]
    fn a_time_later_than_now_says_nothing_and_is_asked_for_at_once() {
        for last in [Attempt::Came(1000.0), Attempt::Failed(1000.0)] {
            assert_eq!((last.stands(999.0), last.due(999.0), last.again(999.0)), (false, true, 999.0), "{last:?}");
            assert!(!last.due(1000.0), "{last:?}: the very moment is no later one");
        }
    }
}
