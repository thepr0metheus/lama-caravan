//! The versions an engine offers beside its pin (#306): tags for a package from git, exactly the versions of `[[newer]]` for one from an
//! archive or from pip, none for a frozen one; and the plan of another version: the package's, its source moved and nothing else.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::VersionOffer;
use crate::domain::runner::{PackageFacts, PackageShelf};
use crate::tests::CatalogBefore;
use rules::EngineSource;
use serde_json::json;

const SUM: &str = "3333333333333333333333333333333333333333333333333333333333333333";

fn built_in(id: &str) -> PackageFacts {
    PackageShelf::built_in().unwrap().facts()[id].clone()
}

fn sample(text: &str) -> PackageFacts {
    PackageShelf::of(&[("sample", text)]).unwrap().facts()["sample"].clone()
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
    assert_eq!(offer.json(frozen.plan.as_ref().unwrap()), json!({"from": "frozen", "why": why}));
    let refused = offer.plan_of(frozen.plan.as_ref().unwrap(), "v0.2.23").unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(
        refused.message.starts_with("strata-ds is frozen on v0.2.13.1, and installs no other version: "),
        "{}",
        refused.message
    );
    let basalt = built_in("basalt");
    let said = VersionOffer::of(&basalt).unwrap().json(basalt.plan.as_ref().unwrap());
    assert_eq!(
        said["newer"][0],
        json!({"version": "0.6.0", "released": "2026-11-28", "notes": basalt.newer[0].notes,
               "archive": "https://github.com/jesdga95/basalt/releases/download/v0.6.0/basalt-v0.6.0-linux-x64.tar.gz", "installs": true}),
        "the archive by its address; its sum stays the package's"
    );
    assert_eq!(said["from"], "newer");
    let moonshine = built_in("moonshine");
    assert_eq!(
        VersionOffer::of(&moonshine).unwrap().json(moonshine.plan.as_ref().unwrap()),
        json!({"from": "newer", "newer": []})
    );
    let sourceless = CatalogBefore::source_of("whisper").shelf().facts()["whisper"].clone();
    assert!(VersionOffer::of(&sourceless).is_none(), "negative: a package that says no source offers nothing");
}

#[test]
fn an_archive_s_newer_version_installs_by_the_package_s_plan_with_its_own_archive_and_nothing_else() {
    let basalt = built_in("basalt");
    let pinned = basalt.plan.as_ref().unwrap();
    let offer = VersionOffer::of(&basalt).unwrap();
    let plan = offer.plan_of(pinned, "0.6.0").unwrap();
    assert_eq!(
        plan.source,
        EngineSource::Archive {
            url: "https://github.com/jesdga95/basalt/releases/download/v0.6.0/basalt-v0.6.0-linux-x64.tar.gz".into(),
            sha256: "e80111049e09a9598959f0e51eb3096f06a4944ad5f1de6c90763b96478917fb".into(),
            version: "0.6.0".into(),
        }
    );
    assert_eq!((plan.version(), plan.tag()), ("0.6.0", "basalt@0.6.0".to_string()), "its folder: ~/engines/basalt/0.6.0");
    assert_eq!(
        (&plan.install, &plan.needs, &plan.fetch),
        (&pinned.install, &pinned.needs, &pinned.fetch),
        "every other part as said"
    );
    for unnamed in ["0.7.0", "0.5.4"] {
        let refused = offer.plan_of(pinned, unnamed).unwrap_err();
        assert_eq!(refused.status, 409, "negative: {unnamed}, which the package does not name");
        assert!(refused.message.contains("versions of this engine come from the caravan's catalog"), "{}", refused.message);
        assert!(refused.message.contains("installs 0.5.5, and names past it 0.6.0"), "{}", refused.message);
    }
    let unpinned = sample(&format!(
        "format = 1\n\n[engine]\nid = \"sample\"\n\n[source.archive]\nurl = \"https://example.org/s-2.tar.gz\"\nsha256 = \"{SUM}\"\n\
         version = \"2\"\n\n[[newer]]\nversion = \"3\"\ndate = 2026-11-28\n"
    ));
    let offer = VersionOffer::of(&unpinned).unwrap();
    assert_eq!(offer.json(unpinned.plan.as_ref().unwrap())["newer"][0]["installs"], json!(false), "named without its archive");
    let refused = offer.plan_of(unpinned.plan.as_ref().unwrap(), "3").unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(
        refused.message.contains("without its archive and its SHA-256"),
        "negative: never installed unpinned: {}",
        refused.message
    );
}

#[test]
fn a_pip_package_s_newer_version_moves_its_first_pin_alone() {
    let facts = sample(
        "format = 1\n\n[engine]\nid = \"sample\"\n\n[source.pip]\npackages = [\"sample-engine[cuda]==1.0\", \"helper==2.1\"]\n\n\
         [[newer]]\nversion = \"1.1\"\ndate = 2026-11-28\nnotes = \"faster\"\n",
    );
    let plan = VersionOffer::of(&facts).unwrap().plan_of(facts.plan.as_ref().unwrap(), "1.1").unwrap();
    assert_eq!(plan.source, EngineSource::Pip { packages: vec!["sample-engine[cuda]==1.1".into(), "helper==2.1".into()] });
    assert_eq!(plan.version(), "1.1", "the version the first pin pins: the folder");
}

#[test]
fn a_tag_installs_by_the_package_s_plan_at_the_commit_a_scout_saw_it_at() {
    let strata = built_in("strata");
    let pinned = strata.plan.as_ref().unwrap();
    let commit = "f".repeat(40);
    let plan = VersionOffer::at_tag(pinned, "v0.2.23", &commit).unwrap();
    assert_eq!(
        plan.source,
        EngineSource::Git { url: "https://github.com/Niko1221/Strata.git".into(), tag: "v0.2.23".into(), commit: commit.clone() }
    );
    assert_eq!(plan.version(), "v0.2.23", "the version is the tag, read as the pinned plan reads it");
    assert_eq!(
        (&plan.install, &plan.needs, &plan.fetch),
        (&pinned.install, &pinned.needs, &pinned.fetch),
        "every other part as said"
    );
    for (tag, commit, why) in
        [("release/1", commit.as_str(), "a tag that names no folder"), ("v1", "nope", "a commit of no form")]
    {
        let refused = VersionOffer::at_tag(pinned, tag, commit).unwrap_err();
        assert_eq!(refused.status, 400, "negative: {why}: {}", refused.message);
    }
    let archive = built_in("basalt");
    assert_eq!(
        VersionOffer::at_tag(archive.plan.as_ref().unwrap(), "v1", &commit).unwrap_err().status,
        409,
        "no repository to tag"
    );
}
