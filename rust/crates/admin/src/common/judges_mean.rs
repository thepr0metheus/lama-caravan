//! A mean of the judges' scores as a person reads it (#779).

/// The rows of /benchmarks go by such a mean and show it: two that are read alike are one.
pub struct JudgesMean;

impl JudgesMean {
    /// To one figure after the comma, and a half goes up. The page rounds the means it counts itself by the same rule (`NominationJudges.shown`), and one table holds
    /// the two: contract/judges_mean.json. A mean put together of thirds may lie a hair under its half.
    pub fn shown(mean: f64) -> f64 {
        (mean * 10.0 + 1e-9).round() / 10.0
    }
}
