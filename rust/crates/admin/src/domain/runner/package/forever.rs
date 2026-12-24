//! What a package's words become in a row whose every word is `&'static`.

/// A copy that lives as long as the program: the one place a package's text is leaked.
///
/// Why a leak, and not owned data in `RunnerRow`: the row is `Copy` and `&'static` all through. Twenty runners of the program keep their
/// rows as `const`, and some ninety readers in the crate hold a row's words past the row (`context_field`, `display_name`, ids collected
/// into lists). Owned strings or `Cow` would turn every one of those consts into a function and every one of those readers into a
/// lifetime, for text that lives as long as the program anyway: the registry is made once, at the controller's start, and kept until it
/// ends.
///
/// The price is named: a reading of the catalog keeps 1.2 MiB for good (measured on 2026-12-24). The words of the rows are 9 KiB of it;
/// the rest are the packages' tables of models (`models.table`, #437), 1 MiB in moonshine's alone, which go the same way with the row
/// they belong to (`PackageShelf::with_files`). The program pays it once. The tests of this crate make registries by the thousand, so
/// they share one reading (`ReadOnce` in tests.rs, #759): with a reading each they held 3.8 GiB.
///
/// Of a package added by link (#224) the row alone comes through here (`LinkRules::row`, #322), once for each change of the engines a
/// person added. What it says beside the row is read into owned data (`PackageFacts`).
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
