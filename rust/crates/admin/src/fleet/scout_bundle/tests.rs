use super::*;
use crate::tests::{TestApp, TestFolder};
use std::path::Path;
use std::sync::Arc;

#[test]
fn a_half_said_bundle_is_no_bundle() {
    let whole = br#"{"commit": "abcd1234", "sha256": "ff", "bytes": 12}"#;
    assert_eq!(
        BundleFacts::read(whole),
        Some(BundleFacts { commit: "abcd1234".to_string(), sha256: "ff".to_string(), bytes: 12, content: None })
    );
    for half in [
        &br#"{"sha256": "ff", "bytes": 12}"#[..],
        br#"{"commit": "", "sha256": "ff", "bytes": 12}"#,
        br#"{"commit": "a", "sha256": "ff"}"#,
        b"not json",
        b"",
    ] {
        assert_eq!(BundleFacts::read(half), None, "{}", String::from_utf8_lossy(half));
    }
}

#[test]
fn one_content_is_one_scout_and_an_unsaid_one_tells_nothing() {
    let facts = |commit: &str, content: &str| {
        let said = json!({"commit": commit, "sha256": "ff", "bytes": 12, "content": content});
        BundleFacts::read(said.to_string().as_bytes()).unwrap()
    };
    let (old, same, other) = (facts("aaaa1111", "c1"), facts("bbbb2222", "c1"), facts("cccc3333", "c2"));
    assert!(same.says_content());
    assert_eq!(same.same_scout(&old), Some(true), "another commit, one content: the same scout");
    assert_eq!(other.same_scout(&old), Some(false));
    let unsaid = BundleFacts::read(br#"{"commit": "dddd4444", "sha256": "ff", "bytes": 12, "content": ""}"#).unwrap();
    assert!(!unsaid.says_content(), "an empty content says nothing");
    assert_eq!(unsaid.same_scout(&old), None, "negative: a release that does not say is not the same scout, and not another");
    assert_eq!(old.same_scout(&unsaid), None);
    assert_eq!(old.view(), json!({"commit": "aaaa1111", "sha256": "ff", "bytes": 12}), "the board's view is unchanged");
}

#[test]
fn the_installer_has_its_two_blanks() {
    for blank in ["@@CONTROLLER@@", "@@BUNDLES@@"] {
        assert!(ScoutBundle::INSTALLER.contains(blank), "{blank}");
    }
}

#[test]
fn a_scout_says_its_release_and_its_platform_and_one_of_before_says_neither() {
    let said = RunningScout::of(&json!({"scoutCommit": "abcd1234", "scoutPlatform": "darwin-arm64"}));
    assert_eq!((said.commit(), said.platform()), (Some("abcd1234"), "darwin-arm64"));
    let before = RunningScout::of(&json!({"scoutCommit": "abcd1234"}));
    assert_eq!(before.platform(), "linux-x86_64", "a scout of before 2026-11-15 was built for Linux on x86_64");
    let no_release = RunningScout::of(&json!({"scoutCommit": "", "scoutPlatform": ""}));
    assert_eq!((no_release.commit(), no_release.platform()), (None, "linux-x86_64"), "negative: empty words say nothing");
    let unknown = RunningScout::of(&json!({"scoutPlatform": "linux-riscv64"}));
    assert_eq!(unknown.platform(), "linux-riscv64", "a platform no release is built for is kept as said, not taken for another");
}

/// A release folder `releases/<commit>` with the bundles of `platforms`, each `{commit, sha256, bytes, content}`; the controller runs from it.
fn release(folder: &Path, commit: &str, platforms: &[(ScoutPlatform, &str, &str)]) -> PathBuf {
    let place = folder.join("releases").join(commit);
    std::fs::create_dir_all(&place).unwrap();
    for (platform, sha256, content) in platforms {
        std::fs::write(place.join(platform.bundle()), platform.word()).unwrap();
        let facts = json!({"commit": commit, "sha256": sha256, "bytes": platform.word().len(), "content": content});
        std::fs::write(place.join(platform.facts()), facts.to_string()).unwrap();
    }
    place
}

const LINUX: ScoutPlatform = ScoutPlatform::LINUX_X86_64;
const MAC: ScoutPlatform = ScoutPlatform::DARWIN_ARM64;

fn with_hosts(app: &Arc<App>, hosts: Value) {
    app.admin.saving(|doc| {
        doc.insert("topology".to_string(), json!({"hosts": hosts}));
    });
}

#[test]
fn each_kind_of_machine_is_handed_the_bundle_of_its_own() {
    let folder = TestFolder::new("scout-bundle-kinds");
    let root = release(&folder.path, "bbbb2222", &[(LINUX, "11aa", "linux-two"), (MAC, "22bb", "mac-two")]);
    release(&folder.path, "aaaa1111", &[(LINUX, "00", "linux-two"), (MAC, "00", "mac-one")]);
    let app = TestApp::over(&root, &[]);
    let bundle = ScoutBundle::of(&app);
    let kinds: Vec<&str> = bundle.carried().iter().map(|(platform, _)| platform.word()).collect();
    assert_eq!(kinds, ["linux-x86_64", "darwin-arm64"]);
    assert_eq!(bundle.file_for("").unwrap(), root.join("scout-bundle.tar.gz"), "a script of before asks with no platform: Linux");
    assert_eq!(bundle.file_for("darwin-arm64").unwrap(), root.join("scout-bundle-darwin-arm64.tar.gz"));
    let refused = bundle.file_for("linux-riscv64").unwrap_err();
    assert_eq!(refused.status, 404);
    assert!(
        refused.message.contains("no scout for linux-riscv64: it carries one for linux-x86_64, darwin-arm64"),
        "{}",
        refused.message
    );

    with_hosts(
        &app,
        json!({
            "mini": {"id": "mini", "scoutCommit": "aaaa1111", "scoutPlatform": "darwin-arm64"},
            "big": {"id": "big", "scoutCommit": "aaaa1111"},
        }),
    );
    let mac = bundle.status("mini", "caravan.test").unwrap();
    assert_eq!(mac["release"], json!({"commit": "bbbb2222", "sha256": "22bb", "bytes": 12}), "the Mac's own bundle: {mac}");
    assert_eq!((mac["platform"].clone(), mac["running"].clone()), (json!("darwin-arm64"), json!("aaaa1111")));
    assert_eq!(mac["sameScout"], false, "its scout changed, the Linux one did not");
    let linux = bundle.status("big", "caravan.test").unwrap();
    assert_eq!(linux["release"]["sha256"], "11aa", "a scout that says no platform is handed the Linux bundle: {linux}");
    assert_eq!(linux["sameScout"], true, "another commit of one Linux scout");
    let nobody = bundle.status("", "caravan.test").unwrap();
    assert_eq!(nobody["platforms"], json!(["linux-x86_64", "darwin-arm64"]));
    assert_eq!(
        (nobody["platform"].clone(), nobody["installCommand"].clone()),
        (Value::Null, json!("curl -fsSL http://caravan.test/scout/install.sh | bash"))
    );
    assert_eq!(bundle.for_host("mini").unwrap().map(|facts| facts.sha256), Some("22bb".to_string()));
}

#[test]
fn a_kind_of_machine_the_release_carries_no_scout_for_is_told_so() {
    let folder = TestFolder::new("scout-bundle-no-mac");
    let root = release(&folder.path, "bbbb2222", &[(LINUX, "11aa", "linux-two")]);
    let app = TestApp::over(&root, &[]);
    let scout = crate::tests::StandIn::table(vec![(
        "/api/scout/update".to_string(),
        "200 OK".to_string(),
        String::new(),
        b"{}".to_vec(),
    )]);
    with_hosts(
        &app,
        json!({"mini": {"id": "mini", "agentUrl": scout.address(), "scoutCommit": "aaaa1111", "scoutPlatform": "darwin-arm64"}}),
    );
    let bundle = ScoutBundle::of(&app);
    let said = bundle.status("mini", "caravan.test").unwrap();
    assert_eq!(
        (said["release"].clone(), said["platform"].clone(), said["platforms"].clone()),
        (Value::Null, json!("darwin-arm64"), json!(["linux-x86_64"]))
    );
    assert_eq!(said["sameScout"], Value::Null, "negative: no bundle to compare with is not the same scout");
    let refused = bundle.update("mini").unwrap_err();
    assert!(!refused.retryable());
    let refused = refused.answered();
    assert_eq!(refused.status, 404);
    assert!(refused.message.contains("no scout for darwin-arm64: it carries one for linux-x86_64"), "{}", refused.message);
    assert!(scout.targets().is_empty(), "negative: the Mac's scout was not handed the Linux bundle");
    assert_eq!(bundle.file_for("darwin-arm64").unwrap_err().status, 404);
}

#[test]
fn the_offer_carries_the_sum_of_the_machine_s_own_bundle() {
    let folder = TestFolder::new("scout-bundle-offer");
    let root = release(&folder.path, "bbbb2222", &[(LINUX, "11aa", "l"), (MAC, "22bb", "m")]);
    let app = TestApp::over(&root, &[]);
    let scout = crate::tests::StandIn::table(Vec::new());
    with_hosts(
        &app,
        json!({
            "mini": {"id": "mini", "agentUrl": scout.address(), "scoutCommit": "aaaa1111", "scoutPlatform": "darwin-arm64"},
            "loose": {"id": "loose", "agentUrl": scout.address(), "scoutPlatform": "darwin-arm64"},
        }),
    );
    let bundle = ScoutBundle::of(&app);
    let (_, offer) = bundle.handing("mini").unwrap();
    assert_eq!(offer, json!({"commit": "bbbb2222", "sha256": "22bb"}));
    let refused = bundle.handing("loose").map(|_| ()).unwrap_err();
    assert_eq!(refused.status, 409, "a scout not installed as a release cannot replace itself, whatever its kind");
}

#[test]
fn a_scout_that_is_no_release_is_told_so_before_its_kind_is_asked() {
    let folder = TestFolder::new("scout-bundle-no-release-first");
    let root = release(&folder.path, "bbbb2222", &[(MAC, "22bb", "m")]);
    let app = TestApp::over(&root, &[]);
    let scout = crate::tests::StandIn::table(Vec::new());
    with_hosts(&app, json!({"bare": {"id": "bare", "agentUrl": scout.address()}}));
    let refused = ScoutBundle::of(&app).handing("bare").map(|_| ()).unwrap_err();
    assert_eq!(refused.status, 409, "negative: not 404 for a Linux bundle it could never take: {}", refused.message);
    assert!(refused.message.contains("cannot replace itself"), "{}", refused.message);
}

#[test]
fn the_script_names_each_kind_of_machine_and_what_must_arrive_there() {
    let folder = TestFolder::new("scout-bundle-script");
    let root = release(&folder.path, "bbbb2222", &[(LINUX, "11aa", "l"), (MAC, "22bb", "m")]);
    let app = TestApp::over(&root, &[]);
    let script = ScoutBundle::of(&app).installer("caravan.test:7990").unwrap();
    assert!(script.contains("CONTROLLER=\"http://caravan.test:7990\""), "the address the request came to");
    assert!(
        script.contains("BUNDLES=\"Linux-x86_64 linux-x86_64 bbbb2222 11aa\nDarwin-arm64 darwin-arm64 bbbb2222 22bb\""),
        "{script}"
    );
    assert!(!script.contains("@@"), "no blank is left");

    let odd = TestFolder::new("scout-bundle-script-odd");
    let root = release(&odd.path, "bbbb2222", &[(LINUX, "11aa\"; rm -rf ~; \"", "l")]);
    let app = TestApp::over(&root, &[]);
    assert_eq!(ScoutBundle::of(&app).installer("caravan.test").unwrap_err().status, 500, "negative: a sum that is no plain word");

    let empty = TestFolder::new("scout-bundle-script-none");
    let app = TestApp::over(&empty.path, &[]);
    assert_eq!(ScoutBundle::of(&app).installer("caravan.test").unwrap_err().status, 404, "no bundle, no script");
    assert_eq!(ScoutBundle::of(&app).file_for("").unwrap_err().status, 404);
}
