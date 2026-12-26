//! What a machine is offered in place of the driver it has (#768): a newer version of the series it is on, and a newer series. The page draws these and
//! nothing else, and only what is offered is installed (`MachineDriver::update`).

use super::facts::DriverReading;
use rules::Coerce;
use serde_json::{Value, json};

/// The offers of one machine.
pub(super) struct DriverOffers;

impl DriverOffers {
    /// The kind of a newer version of the installed series.
    pub(super) const SAME: &'static str = "same";
    /// The kind of a newer series.
    const NEW: &'static str = "new";

    fn word(row: &Value, key: &str) -> String {
        Coerce::text(row.get(key))
    }

    /// The numbers of a version, without the epoch: that is each package's own, and says nothing of two of them.
    fn numbers(row: &Value) -> Vec<u64> {
        DriverReading::version_key(&Self::word(row, "version")).1
    }

    /// The series a driver is of: the first number of its version. The number in the package's name is not it: once a series ends, Ubuntu's package of it
    /// installs the next one under the old name.
    fn series(row: &Value) -> Option<u64> {
        DriverReading::driver_key(&Self::word(row, "version")).first().copied().filter(|series| *series > 0)
    }

    /// Whether the package bears the name of the series it installs: of two packages of one version, the one that does is offered.
    fn is_named_so(row: &Value) -> bool {
        let digits: String = Self::word(row, "package").chars().filter(char::is_ascii_digit).collect();
        Self::series(row).is_some_and(|series| digits == series.to_string())
    }

    /// `[{kind, package, version}]`, the installed series first: only newer than what is installed, and only with its kind of kernel module, for a card
    /// may take the open one (`-open`) and not the other. With no driver there is no series to keep to: the newest one is offered as a new series.
    pub(super) fn of(installed: &[Value], available: &[Value]) -> Vec<Value> {
        let offer = |kind: &str, row: &Value| json!({"kind": kind, "package": row.get("package"), "version": row.get("version")});
        let Some(top) = installed.first() else {
            return DriverReading::pick_newest(available, None).map(|row| offer(Self::NEW, row)).into_iter().collect();
        };
        let (package, series) = (Self::word(top, "package"), Self::series(top));
        let is_open = |row: &Value| Self::word(row, "package").ends_with("-open");
        let newer: Vec<&Value> =
            available.iter().filter(|row| is_open(row) == is_open(top) && DriverReading::is_newer(row, top)).collect();
        let newest = |rows: Vec<&Value>| rows.into_iter().max_by_key(|row| (Self::numbers(row), Self::is_named_so(row))).cloned();
        let of_series = |row: &Value| series.is_some() && Self::series(row) == series && Self::word(row, "package") == package;
        let same = newest(newer.iter().copied().filter(|row| of_series(row)).collect());
        let next = newest(newer.iter().copied().filter(|row| Self::series(row) > series).collect());
        [(Self::SAME, same), (Self::NEW, next)].into_iter().filter_map(|(kind, row)| Some(offer(kind, &row?))).collect()
    }
}

#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test stops where it found something wrong")]

    use super::*;

    fn row(package: &str, version: &str) -> Value {
        json!({"package": package, "version": version})
    }

    /// The offers in short: the kind, the package's end after `nvidia-driver-`, the version.
    fn offers(installed: &[Value], available: &[Value]) -> Vec<(String, String, String)> {
        DriverOffers::of(installed, available)
            .iter()
            .map(|offer| {
                let word = |key: &str| offer[key].as_str().unwrap().to_string();
                (word("kind"), word("package").trim_start_matches("nvidia-driver-").to_string(), word("version"))
            })
            .collect()
    }

    fn said(rows: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
        rows.iter().map(|(kind, package, version)| (kind.to_string(), package.to_string(), version.to_string())).collect()
    }

    #[test]
    fn the_series_that_is_installed_and_the_newest_one_after_it_are_offered() {
        let had = [row("nvidia-driver-700-open", "700.10.01-0ubuntu1")];
        let available = [
            row("nvidia-driver-720-open", "720.01.00-0ubuntu1"),
            row("nvidia-driver-720", "720.01.00-0ubuntu1"),
            row("nvidia-driver-710-open", "710.05.01-0ubuntu1"),
            row("nvidia-driver-700", "700.30.03-0ubuntu1"),
            row("nvidia-driver-700-open", "700.20.02-0ubuntu1"),
            row("nvidia-driver-690-open", "690.90.00-0ubuntu1"),
        ];
        assert_eq!(
            offers(&had, &available),
            said(&[("same", "700-open", "700.20.02-0ubuntu1"), ("new", "720-open", "720.01.00-0ubuntu1")]),
            "neither the other kind of module nor an older series"
        );
    }

    #[test]
    fn nothing_newer_is_no_offer() {
        let had = [row("nvidia-driver-700-open", "700.10.01-0ubuntu1")];
        let same = [row("nvidia-driver-700-open", "700.10.01-0ubuntu1"), row("nvidia-driver-690-open", "690.90.00-0ubuntu1")];
        assert_eq!(offers(&had, &same), said(&[]));
        assert_eq!(offers(&had, &[]), said(&[]), "the lists could not be read, or hold none");
        let rebuilt = [row("nvidia-driver-700-open", "700.10.01-0ubuntu2")];
        assert_eq!(offers(&had, &rebuilt), said(&[("same", "700-open", "700.10.01-0ubuntu2")]), "a new build of the same driver");
    }

    /// Once series 700 ends, its package installs 710 under the old name: that is a new series, whatever the package is called, and the watcher never
    /// takes it by itself.
    #[test]
    fn a_package_that_installs_the_next_series_under_its_old_name_is_no_same_series() {
        let had = [row("nvidia-driver-700-open", "700.10.01-0ubuntu1")];
        let available =
            [row("nvidia-driver-700-open", "710.05.01-0ubuntu1"), row("nvidia-driver-710-open", "710.05.01-0ubuntu1")];
        assert_eq!(offers(&had, &available), said(&[("new", "710-open", "710.05.01-0ubuntu1")]), "the package of its own name");
        assert_eq!(offers(&had, &available[..1]), said(&[("new", "700-open", "710.05.01-0ubuntu1")]));
    }

    /// The package of a series that ended installs the next one, and that series has a package of its own name beside it. The machine keeps to the package it
    /// has: another one is a person's choice, though it brings the same version.
    #[test]
    fn a_newer_version_is_offered_under_the_name_of_the_installed_package() {
        let had = [row("nvidia-driver-700-open", "710.05.01-0ubuntu1")];
        let available =
            [row("nvidia-driver-710-open", "710.06.00-0ubuntu1"), row("nvidia-driver-700-open", "710.06.00-0ubuntu1")];
        assert_eq!(offers(&had, &available), said(&[("same", "700-open", "710.06.00-0ubuntu1")]));
        assert_eq!(offers(&had, &available[..1]), said(&[]), "negative: the other package alone is no newer version of this one");
    }

    /// An epoch before the version (`1:`) is Debian's number and stands before every version of the package alike. Taken for the series, it made one series of
    /// all of them, and the watcher took the next one by itself.
    #[test]
    fn an_epoch_before_the_version_is_no_series() {
        let had = [row("nvidia-driver-700-open", "1:700.10.01-0ubuntu1")];
        let newer = row("nvidia-driver-700-open", "1:700.20.02-0ubuntu1");
        let next = [row("nvidia-driver-710-open", "1:710.05.01-0ubuntu1"), row("nvidia-driver-700-open", "1:710.05.01-0ubuntu1")];
        assert_eq!(
            offers(&had, &next[1..]),
            said(&[("new", "700-open", "1:710.05.01-0ubuntu1")]),
            "the old name, the next series"
        );
        assert_eq!(offers(&had, &next), said(&[("new", "710-open", "1:710.05.01-0ubuntu1")]), "the package of its own name");
        assert_eq!(offers(&had, &[newer]), said(&[("same", "700-open", "1:700.20.02-0ubuntu1")]));
    }

    /// The driver that is installed has an epoch, and the one `apt` has is without: `apt` would have to go back for it, and does not. Offered, it was asked for by
    /// the watcher at every pass, and never came.
    #[test]
    fn a_version_without_the_epoch_of_the_installed_one_is_no_offer() {
        let had = [row("nvidia-driver-700-open", "1:700.20.02-0ubuntu1")];
        for version in ["700.10.01-0ubuntu1", "700.30.03-0ubuntu1", "710.05.01-0ubuntu1"] {
            assert_eq!(offers(&had, &[row("nvidia-driver-700-open", version)]), said(&[]), "{version}");
        }
    }

    /// The package of another series counts its own epochs: neither hides a newer driver, nor makes one of an older.
    #[test]
    fn the_newest_series_is_offered_whatever_epochs_the_packages_have() {
        let had = [row("nvidia-driver-700-open", "1:700.20.02-0ubuntu1")];
        for (tenth, twentieth) in [
            ("710.05.01-0ubuntu1", "720.01.00-0ubuntu1"),
            ("1:710.05.01-0ubuntu1", "720.01.00-0ubuntu1"),
            ("710.05.01-0ubuntu1", "1:720.01.00-0ubuntu1"),
        ] {
            let available = [row("nvidia-driver-710-open", tenth), row("nvidia-driver-720-open", twentieth)];
            assert_eq!(offers(&had, &available), said(&[("new", "720-open", twentieth)]), "{tenth}, {twentieth}");
        }
    }

    #[test]
    fn a_machine_with_no_driver_is_offered_the_newest_as_a_new_series() {
        let available = [row("nvidia-driver-710", "710.05.01-0ubuntu1"), row("nvidia-driver-710-open", "710.05.01-0ubuntu1")];
        assert_eq!(offers(&[], &available), said(&[("new", "710-open", "710.05.01-0ubuntu1")]));
        let unread = [row("nvidia-driver-700-open", "")];
        assert_eq!(
            offers(&unread, &available),
            said(&[("new", "710-open", "710.05.01-0ubuntu1")]),
            "a series that is not known is not the same"
        );
        assert_eq!(offers(&[], &[]), said(&[]));
    }
}
