//! What a package's words become in a row whose every word is `&'static`.

/// A copy that lives as long as the program: the one place a package's text is leaked.
///
/// Why a leak, and not owned data in `RunnerRow`: the row is `Copy` and `&'static` all through. Twenty runners of the program keep their
/// rows as `const`, and some ninety readers in the crate hold a row's words past the row (`context_field`, `display_name`, ids collected
/// into lists). Owned strings or `Cow` would turn every one of those consts into a function and every one of those readers into a
/// lifetime, for text that lives as long as the program anyway: the registry is made once, at the controller's start, and kept until it
/// ends. The price is named: each `RunnerRegistry::new` leaks its copy of the catalog, a few kilobytes, and a test that makes a registry
/// leaks it again until its process ends. A package's table of models (`models.table`, #437) goes the same way, read once with the row
/// it belongs to (`PackageShelf::with_files`). Packages read while the controller runs (#224, added by link) do not come through here: what
/// they say beside a row is read into owned data (`PackageFacts`), and a package by link has no row of the registry yet.
pub(super) struct Forever;

impl Forever {
    /// The text, for good.
    pub(super) fn text(text: &str) -> &'static str {
        Box::leak(text.to_owned().into_boxed_str())
    }

    /// The list, for good.
    pub(super) fn list<T>(items: Vec<T>) -> &'static [T] {
        Box::leak(items.into_boxed_slice())
    }

    /// One thing read from a package, for good: its table of models.
    pub(super) fn one<T>(item: T) -> &'static T {
        Box::leak(Box::new(item))
    }

    /// Words, each for good, in a list for good.
    pub(super) fn words(words: &[&str]) -> &'static [&'static str] {
        Self::list(words.iter().map(|word| Self::text(word)).collect())
    }
}
