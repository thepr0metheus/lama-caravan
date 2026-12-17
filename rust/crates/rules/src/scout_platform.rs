//! The machines a release of the caravan carries a scout for, one bundle each. deploy/nas/release_ship.py builds one for each of them, the
//! controller hands a machine the one of its kind (admin fleet/scout_bundle.rs), and the scout of a machine asks for its own (scout
//! own_release.rs). `contract/scout_platforms.json` is the table of cases, and release_ship.py builds by the same table.

/// One kind of machine a scout is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoutPlatform {
    word: &'static str,
    os: &'static str,
    arch: &'static str,
    uname: &'static str,
    bundle: &'static str,
    facts: &'static str,
    cells: bool,
}

impl ScoutPlatform {
    /// Linux on x86_64, the first one. Its files keep the names a release gave its one bundle before there were two.
    pub const LINUX_X86_64: Self = Self {
        word: "linux-x86_64",
        os: "linux",
        arch: "x86_64",
        uname: "Linux-x86_64",
        bundle: "scout-bundle.tar.gz",
        facts: "scout-bundle.json",
        cells: true,
    };
    /// macOS on Apple Silicon (the owner, 2026-11-15): a scout that reports its machine and runs no cell there.
    pub const DARWIN_ARM64: Self = Self {
        word: "darwin-arm64",
        os: "macos",
        arch: "aarch64",
        uname: "Darwin-arm64",
        bundle: "scout-bundle-darwin-arm64.tar.gz",
        facts: "scout-bundle-darwin-arm64.json",
        cells: false,
    };
    /// Every one, in the order the controller lists them.
    pub const ALL: [Self; 2] = [Self::LINUX_X86_64, Self::DARWIN_ARM64];
    /// The one meant where none is said. A scout or an install script of before 2026-11-15 names no platform, and each of them was built for
    /// Linux on x86_64: the only machine a release carried a scout for then.
    pub const UNSAID: Self = Self::LINUX_X86_64;

    /// The platform of a program built for `os` and `arch`, as Rust names them (`std::env::consts`); `None` for a machine no release is
    /// built for.
    pub fn of_build(os: &str, arch: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|platform| platform.os == os && platform.arch == arch)
    }

    /// The platform `word` names; `None` for a word that names none.
    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|platform| platform.word == word)
    }

    /// Its word: what a scout reports and asks for, and what a release says.
    pub fn word(self) -> &'static str {
        self.word
    }

    /// Whether a scout of this kind runs assemblies on its machine, and so installs the engines they run on (#224): one that reports its
    /// machine alone does neither.
    pub fn runs_cells(self) -> bool {
        self.cells
    }

    /// The machine as `uname -s`-`uname -m` names it: what the install script finds there.
    pub fn uname(self) -> &'static str {
        self.uname
    }

    /// The file of its bundle in a release.
    pub fn bundle(self) -> &'static str {
        self.bundle
    }

    /// The file of a release that says what its bundle is.
    pub fn facts(self) -> &'static str {
        self.facts
    }
}

#[cfg(test)]
mod tests {
    use super::ScoutPlatform;

    #[test]
    fn each_platform_has_files_of_its_own() {
        let mut files: Vec<&str> = ScoutPlatform::ALL.iter().flat_map(|platform| [platform.bundle(), platform.facts()]).collect();
        let count = files.len();
        files.sort_unstable();
        files.dedup();
        assert_eq!(files.len(), count, "two platforms share a file: one bundle would overwrite the other");
    }
}
