//! The versions a package names beside its pin (#306): tags for a package from git, exactly the versions of `[[newer]]` for one from an
//! archive or from pip, none for a frozen one. Since #715 these are words for the page: the caravan installs none of them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::VersionOffer;
use crate::domain::runner::{PackageFacts, PackageShelf};
use crate::tests::CatalogBefore;
use serde_json::json;

fn built_in(id: &str) -> PackageFacts {
    PackageShelf::built_in().unwrap().facts()[id].clone()
}

#[test]
fn a_package_from_git_offers_its_tags_a_frozen_one_none_and_one_from_an_archive_or_pip_exactly_its_newer_versions() {
    let strata = built_in("strata");
    let Some(VersionOffer::Tags(url)) = VersionOffer::of(&strata) else { panic!("strata installs from git") };
    assert_eq!(url, "https://github.com/Niko1221/Strata.git", "the repository its source names");
    let frozen = built_in("strata-ds");
    let offer = VersionOffer::of(&frozen).unwrap();
    let Some(why) = frozen.frozen.as_deref() else { panic!("strata-ds is frozen") };
    assert_eq!(offer, VersionOffer::Frozen(why), "negative: a frozen package offers no tag, though it installs from git");
    assert_eq!(offer.json(), json!({"from": "frozen", "why": why}));
    let basalt = built_in("basalt");
    let said = VersionOffer::said(&basalt);
    assert_eq!(
        said["newer"][0],
        json!({"version": "0.6.0", "released": "2026-11-28", "notes": basalt.newer[0].notes,
               "archive": "https://github.com/jesdga95/basalt/releases/download/v0.6.0/basalt-v0.6.0-linux-x64.tar.gz"}),
        "the archive by its address; its sum stays the package's, and no word says the caravan installs it"
    );
    assert_eq!(said["from"], "newer");
    let moonshine = built_in("moonshine");
    assert_eq!(VersionOffer::said(&moonshine), json!({"from": "newer", "newer": []}));
    let sourceless = CatalogBefore::source_of("whisper").shelf().facts()["whisper"].clone();
    assert!(VersionOffer::of(&sourceless).is_none(), "negative: a package that says no source offers nothing");
}
