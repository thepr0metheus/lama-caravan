//! A line a program would say again and again for as long as its cause stands, said once a minute at the most.

/// One such line. What is not said is counted, and the next one said tells how many there were.
#[derive(Debug, Default)]
pub struct Seldom {
    /// When it was said last, on a clock that only goes forward; `None`: never yet.
    said_at: Option<f64>,
    unsaid: u64,
}

impl Seldom {
    /// How long after it was said it is not said again, in seconds.
    pub const EVERY: f64 = 60.0;

    /// `words`, on `now` of a clock that only goes forward: as they are to be said, or `None` within a minute of the last.
    pub fn words(&mut self, words: &str, now: f64) -> Option<String> {
        if self.said_at.is_some_and(|at| now - at < Self::EVERY) {
            self.unsaid += 1;
            return None;
        }
        self.said_at = Some(now);
        match std::mem::take(&mut self.unsaid) {
            0 => Some(words.to_string()),
            unsaid => Some(format!("{words} (and {unsaid} more since this was last said)")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_said_once_a_minute_and_tells_how_many_it_left_out() {
        let mut full = Seldom::default();
        assert_eq!(full.words("no files", 5.0).as_deref(), Some("no files"), "the first is said at once");
        assert_eq!([5.1, 30.0, 64.9].map(|now| full.words("no files", now)), [None, None, None]);
        assert_eq!(full.words("no files", 65.0).as_deref(), Some("no files (and 3 more since this was last said)"));
        assert_eq!(full.words("no files", 66.0), None);
        assert_eq!(full.words("no memory", 125.0).as_deref(), Some("no memory (and 1 more since this was last said)"));
        assert_eq!(full.words("no files", 500.0).as_deref(), Some("no files"), "none was left out since");
    }
}
