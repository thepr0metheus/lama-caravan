//! The running release: its commit and its version.
use super::App;
use crate::common::checkout::CheckoutCommit;

impl App {
    /// The commit this controller runs, in its short form; "" when nothing says it. Read once: it cannot change under a running program.
    pub fn running_commit(&self) -> String {
        self.commit
            .get_or_init(|| {
                CheckoutCommit::of(
                    &self.paths.project_root,
                    true,
                    self.env.get(CheckoutCommit::BAKED_ENV),
                    self.commands.as_ref(),
                )
                .commit
            })
            .clone()
    }

    /// The release's own version (issue #44): the SEMVER file the delivery writes beside the code, bumped each release. Read once; a checkout with no SEMVER (a dev build) keeps the compiled base version, never a guessed number.
    pub fn running_version(&self) -> String {
        self.version
            .get_or_init(|| {
                let said = std::fs::read_to_string(self.paths.project_root.join("SEMVER"))
                    .map(|text| text.trim().to_string())
                    .unwrap_or_default(); // absent-ok: no SEMVER file is a dev build; it keeps the compiled base version.
                if Self::is_semver(&said) { said } else { crate::VERSION.to_string() }
            })
            .clone()
    }

    /// A release version of the shape major.minor.patch (issue #44); anything else is not a version and is not shown.
    fn is_semver(text: &str) -> bool {
        let parts: Vec<&str> = text.split('.').collect();
        parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod version_tests {
    use super::App;

    #[test]
    fn a_version_is_three_numbers() {
        assert!(App::is_semver("2.1.0"));
        assert!(App::is_semver("2.1.10"));
        assert!(App::is_semver("10.20.30"));
        assert!(!App::is_semver(""));
        assert!(!App::is_semver("2.1"));
        assert!(!App::is_semver("2.1.x"));
        assert!(!App::is_semver("v2.1.0"));
        assert!(!App::is_semver("2.1.0.4"));
        assert!(!App::is_semver("$Format:%h$"));
    }
}
