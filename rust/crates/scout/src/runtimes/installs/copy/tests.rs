//! The caravan's copy on this machine's own `git`, `tar` and `python3`, with no network (#225): the pieces a scout makes — a repository's
//! snapshot, the wheels of an installed version — and an install that takes a copy's pieces first, from a stand-in of the controller, and
//! its author's when a piece does not serve.

use super::super::tests::{ended, environment, installs, installs_of, plan, repository, sh, wheel};
use super::super::*;
use crate::commands::SystemCommands;
use crate::tests::{StandIn, TestFolder};
use std::collections::BTreeMap;
use std::time::Duration;

/// The copy job, once it ended.
fn made(installs: &EngineInstalls) -> Value {
    for _ in 0..1200 {
        let status = installs.copy_status_since(0);
        if status.get("done") == Some(&json!(true)) {
            return status;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("the copy was not made: {}", installs.copy_status_since(0));
}

/// A stand-in of the controller serving `files`, (SHA-256, bytes) each, as `GET /api/engines/copies/piece?sha256=`; any other is 404.
fn controller(files: Vec<(String, Vec<u8>)>) -> StandIn {
    StandIn::serving(move |head| {
        let found = files.iter().find(|(sha256, _)| head.starts_with(&format!("GET /api/engines/copies/piece?sha256={sha256} ")));
        match found {
            Some((_, bytes)) => StandIn::answer("200 OK", bytes),
            None => StandIn::answer("404 Not Found", b"{\"error\": \"no such piece\"}"),
        }
    })
}

/// The piece `name` the job made, its facts and its bytes.
fn piece(installs: &EngineInstalls, status: &Value, name: &str) -> (Value, Vec<u8>) {
    let pieces = status["pieces"].as_array().cloned().unwrap_or_default();
    let found = pieces.into_iter().find(|piece| piece["name"] == json!(name)).unwrap_or_else(|| panic!("no {name}: {status}"));
    (found, std::fs::read(installs.copy_piece(name).unwrap()).unwrap())
}

fn handed(pieces: &[&Value]) -> Value {
    let pieces: Vec<Value> =
        pieces.iter().map(|piece| json!({"kind": piece["kind"], "name": piece["name"], "sha256": piece["sha256"]})).collect();
    json!({"pieces": pieces})
}

fn lines(status: &Value) -> Vec<String> {
    status["lines"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

#[test]
fn a_snapshot_is_made_at_the_pinned_commit_and_an_install_takes_it_from_the_copy_when_its_author_is_gone() {
    let test = TestFolder::new("copy-snapshot");
    let environment = environment(&test.path);
    let commit = repository(&test.path.join("repo"), &environment);
    let maker = installs(&test.path, Arc::new(SystemCommands), environment.clone());
    let source = json!({"git": {"url": format!("file://{}", test.path.join("repo").display()), "tag": "v1", "commit": commit}});
    maker.make_copy(&plan("sample", source.clone(), json!([]))).unwrap();
    let status = made(&maker);
    assert_eq!(status["rc"], json!(0), "{status}");
    let (snapshot, bytes) = piece(&maker, &status, "source.tar.gz");
    assert_eq!((snapshot["kind"].clone(), snapshot["commit"].clone()), (json!("git"), json!(commit)));
    assert_eq!(snapshot["bytes"], json!(bytes.len()));
    assert_eq!(snapshot["sha256"], json!(net::Sha256::of(&bytes)), "the sum said is the file's");
    assert_eq!(maker.copy_piece("nothing.tar").unwrap_err().status, 404, "negative: only a piece the job made");
    assert_eq!(maker.copy_piece("../../etc/passwd").unwrap_err().status, 404);
    std::fs::rename(test.path.join("repo"), test.path.join("gone")).unwrap();
    let stand_in = controller(vec![(snapshot["sha256"].as_str().unwrap().to_string(), bytes)]);
    let installer = installs_of(&test.path.join("other"), Arc::new(SystemCommands), environment, stand_in.address());
    let mut body = plan("sample", source, json!([{"run": "sh serve.sh > built.txt"}]));
    body.insert("copy".to_string(), handed(&[&snapshot]));
    installer.install(&body, None).unwrap();
    let status = ended(&installer);
    assert_eq!(status["rc"], json!(0), "the author is gone and the copy served: {status}");
    let folder = test.path.join("other/engines/sample/v1");
    assert_eq!(std::fs::read_to_string(folder.join("built.txt")).unwrap(), "serving\n", "the step ran on the copy's files");
    let said = lines(&status);
    assert!(said.contains(&"taking source.tar.gz from the caravan's copy".to_string()), "{said:?}");
    let checked = format!("the copy's snapshot is at {commit}, the pinned commit, every object and file its own");
    assert!(said.contains(&checked), "{said:?}");
    assert!(!said.iter().any(|line| line.starts_with("$ git fetch")), "negative: the author was not asked: {said:?}");
    assert!(stand_in.asked()[0].contains("X-Caravan-Token: fleet"), "the controller is asked with the fleet token");
    let mark = EngineShelf::mark(&folder).flatten().unwrap();
    assert_eq!((mark["state"].clone(), mark["commit"].clone()), (json!("installed"), json!(commit)));
    assert!(!folder.join(".caravan-download").exists(), "the piece goes once unpacked");
    assert_eq!(maker.copy_done().unwrap(), json!({"ok": true, "removed": true}));
    assert!(!test.path.join("engines/.caravan-copy").exists(), "the copy's folder is let go");
}

/// A repository with a submodule: the snapshot carries the submodule checked out at the commit its superproject records, and an install
/// from it has it whole with no remote to ask. Git refuses submodules over `file://` unless told: the test's environment tells it.
#[test]
fn a_snapshot_carries_its_submodules_at_their_recorded_commits() {
    let test = TestFolder::new("copy-submodule");
    let mut environment = environment(&test.path);
    for (key, value) in [("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_KEY_0", "protocol.file.allow"), ("GIT_CONFIG_VALUE_0", "always")]
    {
        environment.insert(key.to_string(), value.to_string());
    }
    let commit_of = |folder: &Path| sh(folder, &environment, "git rev-parse HEAD");
    let library = test.path.join("library");
    repository(&library, &environment);
    let top = test.path.join("top");
    repository(&top, &environment);
    let identity = "-c user.name=t -c user.email=t@example.org";
    sh(&top, &environment, &format!("git submodule add -q file://{} lib", library.display()));
    sh(&top, &environment, &format!("git {identity} commit -q -m library && git tag -f v1"));
    let commit = commit_of(&top);
    let maker = installs(&test.path, Arc::new(SystemCommands), environment.clone());
    let source = json!({"git": {"url": format!("file://{}", top.display()), "tag": "v1", "commit": commit}});
    maker.make_copy(&plan("sample", source.clone(), json!([]))).unwrap();
    let status = made(&maker);
    assert_eq!(status["rc"], json!(0), "{status}");
    assert!(lines(&status).iter().any(|line| line.starts_with("$ git submodule update --init --recursive --depth 1")));
    let (snapshot, bytes) = piece(&maker, &status, "source.tar.gz");
    std::fs::rename(&top, test.path.join("top-gone")).unwrap();
    std::fs::rename(&library, test.path.join("library-gone")).unwrap();
    let stand_in = controller(vec![(snapshot["sha256"].as_str().unwrap().to_string(), bytes)]);
    let installer = installs_of(&test.path.join("other"), Arc::new(SystemCommands), environment.clone(), stand_in.address());
    let mut body = plan("sample", source, json!([]));
    body.insert("copy".to_string(), handed(&[&snapshot]));
    installer.install(&body, None).unwrap();
    let status = ended(&installer);
    assert_eq!(status["rc"], json!(0), "no remote at all, and the snapshot served: {status}");
    let folder = test.path.join("other/engines/sample/v1");
    assert_eq!(std::fs::read_to_string(folder.join("lib/serve.sh")).unwrap(), "echo serving\n", "the submodule is checked out");
}

#[test]
fn a_copy_that_does_not_serve_gives_way_to_its_author_and_the_log_says_why() {
    let test = TestFolder::new("copy-gives-way");
    let environment = environment(&test.path);
    let first = repository(&test.path.join("repo"), &environment);
    let maker = installs(&test.path, Arc::new(SystemCommands), environment.clone());
    let url = format!("file://{}", test.path.join("repo").display());
    maker.make_copy(&plan("sample", json!({"git": {"url": url, "tag": "v1", "commit": first}}), json!([]))).unwrap();
    let status = made(&maker);
    let (snapshot, bytes) = piece(&maker, &status, "source.tar.gz");
    let repo = test.path.join("repo");
    sh(&repo, &environment, "echo two > two.txt && git add two.txt");
    sh(&repo, &environment, "git -c user.name=t -c user.email=t@example.org commit -q -m two && git tag v2");
    let second = sh(&repo, &environment, "git rev-parse HEAD");
    let sum = snapshot["sha256"].as_str().unwrap().to_string();
    let stand_in = controller(vec![(sum.clone(), bytes), ("0".repeat(64), b"rot".to_vec())]);
    let installer = installs_of(&test.path.join("other"), Arc::new(SystemCommands), environment, stand_in.address());
    let mut body = plan("sample", json!({"git": {"url": url, "tag": "v2", "commit": second}}), json!([]));
    body.insert("copy".to_string(), handed(&[&snapshot]));
    installer.install(&body, None).unwrap();
    let status = ended(&installer);
    assert_eq!(status["rc"], json!(0), "{status}");
    let said = lines(&status);
    let refused =
        format!("the caravan's copy of source.tar.gz did not serve: the snapshot is at {first}, the package pins {second}");
    assert!(
        said.iter().any(|line| line.starts_with(&refused)),
        "a snapshot of another commit is refused by git's word: {said:?}"
    );
    assert!(said.iter().any(|line| line.starts_with("$ git fetch")), "the author's tag then: {said:?}");
    let folder = test.path.join("other/engines/sample/v2");
    assert!(folder.join("two.txt").is_file() && EngineShelf::mark(&folder).flatten().unwrap()["commit"] == json!(second));
    let mut rotten = snapshot.clone();
    rotten["sha256"] = json!("0".repeat(64));
    let mut body = plan("sample", json!({"git": {"url": url, "tag": "v1", "commit": first}}), json!([]));
    body.insert("copy".to_string(), handed(&[&rotten]));
    installer.install(&body, None).unwrap();
    let said = lines(&ended(&installer));
    let refused = "the caravan's copy of source.tar.gz did not serve: its SHA-256 is";
    assert!(said.iter().any(|line| line.starts_with(refused)), "a piece of another sum is refused by its sum: {said:?}");
    assert_eq!(installer.installed().as_array().map(Vec::len), Some(2), "and the author's files installed it");
}

/// A snapshot that is not as committed — a file and a folder git does not know — is refused by git's word, and what it left is cleared
/// before the author's files come: nothing of a refused copy stays in the version's folder.
#[test]
fn a_snapshot_not_as_committed_is_refused_and_leaves_nothing_behind() {
    let test = TestFolder::new("copy-planted");
    let environment = environment(&test.path);
    let first = repository(&test.path.join("repo"), &environment);
    let maker = installs(&test.path, Arc::new(SystemCommands), environment.clone());
    let url = format!("file://{}", test.path.join("repo").display());
    let pinned = plan("sample", json!({"git": {"url": url, "tag": "v1", "commit": first}}), json!([]));
    maker.make_copy(&pinned).unwrap();
    let status = made(&maker);
    let (snapshot, bytes) = piece(&maker, &status, "source.tar.gz");
    let unpacked = test.path.join("unpacked");
    std::fs::create_dir_all(&unpacked).unwrap();
    std::fs::write(test.path.join("source.tar.gz"), &bytes).unwrap();
    let plant = "tar -xzf ../source.tar.gz && echo planted > planted.txt && mkdir planted && echo in > planted/inside.txt";
    sh(&unpacked, &environment, plant);
    sh(&unpacked, &environment, "tar -czf ../planted.tar.gz .");
    let planted = std::fs::read(test.path.join("planted.tar.gz")).unwrap();
    let sum = net::Sha256::of(&planted);
    let mut handed_piece = snapshot.clone();
    handed_piece["sha256"] = json!(sum);
    let stand_in = controller(vec![(sum, planted)]);
    let installer = installs_of(&test.path.join("other"), Arc::new(SystemCommands), environment, stand_in.address());
    let mut body = pinned.clone();
    body.insert("copy".to_string(), handed(&[&handed_piece]));
    installer.install(&body, None).unwrap();
    let status = ended(&installer);
    assert_eq!(status["rc"], json!(0), "{status}");
    let said = lines(&status);
    let refused = "the caravan's copy of source.tar.gz did not serve: the snapshot is not as committed: ";
    assert!(said.iter().any(|line| line.starts_with(refused)), "files git does not know refuse the snapshot: {said:?}");
    let folder = test.path.join("other/engines/sample/v1");
    assert!(folder.join("serve.sh").is_file(), "the author's files installed it");
    assert!(
        !folder.join("planted.txt").exists() && !folder.join("planted").exists(),
        "negative: nothing of the refused copy stays"
    );
}

/// What a copy takes of the machine is asked before its job: tar always, git for a repository, python3 only for a pip source not
/// installed whole here. A machine that lacks one is refused by its name; one that has them is asked for nothing more.
#[test]
fn a_copy_asks_the_machine_only_for_the_tools_its_source_takes() {
    let test = TestFolder::new("copy-tools");
    let full = environment(&test.path);
    let first = repository(&test.path.join("repo"), &full);
    let bin = test.path.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let with = |tools: &[&str]| {
        for tool in tools {
            let found = sh(&test.path, &full, &format!("command -v {tool}"));
            drop(std::fs::remove_file(bin.join(tool)));
            std::os::unix::fs::symlink(found, bin.join(tool)).unwrap();
        }
        let mut bare = full.clone();
        bare.insert("PATH".to_string(), bin.display().to_string());
        installs(&test.path, Arc::new(SystemCommands), bare)
    };
    let url = format!("file://{}", test.path.join("repo").display());
    let git = plan("sample", json!({"git": {"url": url, "tag": "v1", "commit": first}}), json!([]));
    let refused = with(&["tar"]).make_copy(&git).unwrap_err();
    assert_eq!((refused.status, refused.message.ends_with(": git")), (409, true), "a repository takes git: {}", refused.message);
    let maker = with(&["git", "gzip"]);
    let pip = plan("piped", json!({"pip": {"packages": ["sample==1.0"]}}), json!([]));
    let refused = maker.make_copy(&pip).unwrap_err();
    assert_eq!((refused.status, refused.message.ends_with(": python3")), (409, true), "pip takes python3: {}", refused.message);
    maker.make_copy(&git).unwrap();
    for _ in 0..600 {
        if maker.copy_status()["done"] == json!(true) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("negative: a repository's copy takes no python3, and its job began and ended: {}", maker.copy_status());
}

/// The copy job of an archive's version installed here with a venv at `venv` under its folder whose Python does not answer: its status
/// once it ended.
fn copy_of_a_mute_venv(test: &TestFolder, venv: &str) -> Value {
    let environment = environment(&test.path);
    let folder = test.path.join("engines/sample/1");
    std::fs::create_dir_all(folder.join(venv).join("bin")).unwrap();
    std::fs::write(folder.join(venv).join("pyvenv.cfg"), "home = /nowhere\n").unwrap();
    std::fs::write(folder.join(venv).join("bin/python"), "#!/bin/sh\nexit 3\n").unwrap();
    sh(&folder, &environment, &format!("chmod +x {venv}/bin/python"));
    std::fs::write(folder.join(EngineShelf::MARK), json!({"state": "installed"}).to_string()).unwrap();
    let maker = installs(&test.path, Arc::new(SystemCommands), environment);
    let source = json!({"archive": {"url": "https://example.org/e.tar.gz", "sha256": "a".repeat(64), "version": "1"}});
    maker.make_copy(&plan("sample", source, json!([]))).unwrap();
    let mut status = maker.copy_status_since(0);
    for _ in 0..600 {
        if status["done"] == json!(true) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        status = maker.copy_status_since(0);
    }
    status
}

/// A venv of the installed version whose Python does not say its packages ends the copy's job in words, with no exit of its own
/// (`rc` -1): its wheels are not taken for none. A venv is looked for three folders deep and no deeper: a version with none takes no
/// wheels, and its copy says so (#323).
#[test]
fn a_venv_that_does_not_answer_ends_the_copy_in_words() {
    let test = TestFolder::new("copy-mute-venv");
    let status = copy_of_a_mute_venv(&test, "a/b/venv");
    let words = format!("the Python of {} did not say its packages", test.path.join("engines/sample/1/a/b/venv").display());
    assert_eq!((status["rc"].clone(), status["error"].clone()), (json!(-1), json!(words)), "{status}");
    let deeper = TestFolder::new("copy-deep-venv");
    let status = copy_of_a_mute_venv(&deeper, "a/b/c/venv");
    let why = format!("{} holds no venv", deeper.path.join("engines/sample/1").display());
    assert_eq!(status["rc"], json!(0), "negative: a venv four folders deep is not the version's: {status}");
    assert!(lines(&status).contains(&format!("no wheels: {why}")), "{status}");
    assert_eq!(status["wheels"], json!({"state": "none", "why": why}));
}

/// The version installed under `engines/sample/1` of `test`, with a venv as uv makes one — no pip in it —, holding the packages of the
/// folder `wheels` unpacked as an installer unpacks a wheel, and the packages `ghosts` no index has (their `.dist-info` alone).
fn pipless_venv(test: &TestFolder, environment: &BTreeMap<String, String>, ghosts: &[&str]) {
    let folder = test.path.join("engines/sample/1");
    std::fs::create_dir_all(&folder).unwrap();
    sh(&folder, environment, "python3 -m venv --without-pip .venv");
    let wheels = test.path.join("wheels").display().to_string();
    let mut script = format!(
        "site=$(echo .venv/lib/python*/site-packages) && python3 -m zipfile -e {wheels}/sample-1.0-py3-none-any.whl $site"
    );
    for ghost in ghosts {
        let metadata = format!("Metadata-Version: 2.1\\nName: {ghost}\\nVersion: 9.9\\n");
        script.push_str(&format!(
            " && mkdir $site/{ghost}-9.9.dist-info && printf '{metadata}' > $site/{ghost}-9.9.dist-info/METADATA"
        ));
    }
    sh(&folder, environment, &script);
    std::fs::write(folder.join(EngineShelf::MARK), json!({"state": "installed"}).to_string()).unwrap();
}

/// Issue #323: a venv uv made has no pip to say its packages or to download them. Its Python says them, a pip of the copy's own made
/// from that Python downloads them, and what pip finds nowhere is named in the copy — the rest of its wheels kept, not the copy lost.
#[test]
fn a_venv_with_no_pip_gives_its_wheels_and_the_copy_names_what_pip_found_nowhere() {
    let test = TestFolder::new("copy-pipless");
    let mut environment = environment(&test.path);
    wheel(&test.path.join("wheels"), &environment);
    environment.insert("PIP_NO_INDEX".to_string(), "1".to_string());
    environment.insert("PIP_FIND_LINKS".to_string(), test.path.join("wheels").display().to_string());
    pipless_venv(&test, &environment, &["ghost"]);
    let maker = installs(&test.path, Arc::new(SystemCommands), environment);
    let source = json!({"archive": {"url": "https://example.org/e.tar.gz", "sha256": "a".repeat(64), "version": "1"}});
    maker.make_copy(&plan("sample", source, json!([]))).unwrap();
    let status = made(&maker);
    assert_eq!(status["rc"], json!(0), "{status}");
    let (wheels, _) = piece(&maker, &status, "wheels.tar");
    assert_eq!(wheels["count"], json!(1), "the wheel pip found: {wheels}");
    assert_eq!(status["wheels"]["state"], json!("held"), "{status}");
    let left = status["wheels"]["left"].as_array().cloned().unwrap_or_default();
    assert_eq!(left.len(), 1, "{status}");
    assert_eq!(left[0]["name"], json!("ghost"));
    assert!(left[0]["why"].as_str().is_some_and(|why| why.starts_with("pip did not download ghost==9.9: ")), "{status}");
    assert!(lines(&status).iter().any(|line| line == "pip refused the list of 2 packages: each of them alone"), "{status}");
}

/// A venv none of whose packages pip finds ends the copy in pip's words: wheels that hold nothing of the version are not kept as its.
#[test]
fn a_venv_none_of_whose_wheels_pip_finds_ends_the_copy_in_words() {
    let test = TestFolder::new("copy-pipless-none");
    let mut environment = environment(&test.path);
    wheel(&test.path.join("wheels"), &environment);
    environment.insert("PIP_NO_INDEX".to_string(), "1".to_string());
    environment.insert("PIP_FIND_LINKS".to_string(), test.path.join("void").display().to_string());
    pipless_venv(&test, &environment, &[]);
    let maker = installs(&test.path, Arc::new(SystemCommands), environment);
    let source = json!({"archive": {"url": "https://example.org/e.tar.gz", "sha256": "a".repeat(64), "version": "1"}});
    maker.make_copy(&plan("sample", source, json!([]))).unwrap();
    let status = made(&maker);
    let venv = test.path.join("engines/sample/1/.venv").display().to_string();
    assert_eq!(status["rc"], json!(-1), "{status}");
    let words = format!("pip downloaded none of the wheels of {venv}: pip did not download sample==1.0: ");
    assert!(status["error"].as_str().is_some_and(|error| error.starts_with(&words)), "{status}");
    assert_eq!(status["wheels"], Value::Null, "negative: a copy not made says nothing of its wheels");
}

#[test]
fn an_archive_and_a_file_beside_it_come_from_the_copy_before_their_author() {
    let test = TestFolder::new("copy-archive");
    let environment = environment(&test.path);
    let release = test.path.join("release/bin");
    std::fs::create_dir_all(&release).unwrap();
    std::fs::write(release.join("engine"), "#!/bin/sh\necho engine\n").unwrap();
    sh(&test.path.join("release"), &environment, "tar -czf ../engine.tar.gz .");
    let archive = std::fs::read(test.path.join("engine.tar.gz")).unwrap();
    let (archive_sum, kernels_sum) = (net::Sha256::of(&archive), net::Sha256::of(b"kernels"));
    let stand_in = controller(vec![(archive_sum.clone(), archive), (kernels_sum.clone(), b"kernels".to_vec())]);
    let installer = installs_of(&test.path, Arc::new(SystemCommands), environment, stand_in.address());
    let gone = "http://127.0.0.1:9/gone";
    let source = json!({"archive": {"url": format!("{gone}/engine.tar.gz"), "sha256": archive_sum, "version": "b1"}});
    let mut body = plan("packed", source, json!([{"run": "cat kernels.bin > seen.txt"}]));
    body["plan"]["fetch"] = json!([{"url": format!("{gone}/kernels.bin"), "sha256": kernels_sum, "name": "kernels.bin"}]);
    body.insert(
        "copy".to_string(),
        json!({"pieces": [
            {"kind": "archive", "name": "engine.tar.gz", "sha256": archive_sum},
            {"kind": "fetch", "name": "kernels.bin", "sha256": kernels_sum}
        ]}),
    );
    installer.install(&body, None).unwrap();
    let status = ended(&installer);
    assert_eq!(status["rc"], json!(0), "the authors are not there, and the copy served: {status}");
    let folder = test.path.join("engines/packed/b1");
    assert_eq!(std::fs::read_to_string(folder.join("bin/engine")).unwrap(), "#!/bin/sh\necho engine\n");
    assert_eq!(std::fs::read_to_string(folder.join("seen.txt")).unwrap(), "kernels");
    let said = lines(&status);
    assert!(said.contains(&"taking engine.tar.gz from the caravan's copy".to_string()), "{said:?}");
    assert!(said.contains(&"taking kernels.bin from the caravan's copy".to_string()), "{said:?}");
    assert!(!said.iter().any(|line| line.starts_with(&format!("fetching {gone}"))), "negative: no author asked: {said:?}");
    assert_eq!(InstallCopy::read(Some(&json!({"pieces": [{"kind": "image"}]})), "", "").unwrap_err().status, 400);
    assert!(InstallCopy::read(None, "", "").unwrap().is_none(), "no copy handed is none");
}

/// A copy handed with an install is read whole or refuses it: one wrong field of one piece is enough. A piece is found by its kind and,
/// when the plan pins it, by its sum too — a fetched file is never taken for the archive of the same bytes.
#[test]
fn a_handed_copy_is_read_whole_and_its_pieces_are_found_by_their_kind_and_pin() {
    let (a, b) = ("a".repeat(64), "b".repeat(64));
    for piece in [
        json!({"kind": "image", "name": "e.tar.gz", "sha256": a}),
        json!({"kind": "archive", "name": "", "sha256": a}),
        json!({"kind": "archive", "name": "e.tar.gz", "sha256": "not a sum"}),
    ] {
        let refused = InstallCopy::read(Some(&json!({"pieces": [piece]})), "http://controller", "t").unwrap_err();
        assert_eq!(refused.status, 400, "negative: {piece}");
    }
    let said = json!({"pieces": [{"kind": "archive", "name": "e.tar.gz", "sha256": a}, {"kind": "fetch", "name": "k.bin", "sha256": b}]});
    let copy = InstallCopy::read(Some(&said), "http://controller/", "t").unwrap().unwrap();
    let named = |kind: &str, sum: Option<&str>| copy.piece(kind, sum).map(|piece| piece.name.clone());
    assert_eq!(
        (named("archive", Some(&a)), named("fetch", Some(&b)), named("fetch", None)),
        (Some("e.tar.gz".into()), Some("k.bin".into()), Some("k.bin".into()))
    );
    assert_eq!(
        (named("fetch", Some(&a)), named("archive", Some(&b)), named("git", None)),
        (None, None, None),
        "negative: kind and pin together"
    );
    let archive = copy.piece("archive", None).unwrap();
    let url = format!("http://controller/api/engines/copies/piece?sha256={a}");
    assert_eq!((copy.url(archive), copy.fields().to_vec()), (Some(url), vec![("X-Caravan-Token", "t".to_string())]));
}

#[test]
fn the_wheels_of_an_installed_version_are_kept_and_handed_to_pip_when_the_index_has_none() {
    let test = TestFolder::new("copy-wheels");
    let mut environment = environment(&test.path);
    wheel(&test.path.join("wheels"), &environment);
    environment.insert("PIP_NO_INDEX".to_string(), "1".to_string());
    environment.insert("PIP_FIND_LINKS".to_string(), test.path.join("wheels").display().to_string());
    let maker = installs(&test.path, Arc::new(SystemCommands), environment.clone());
    let source = json!({"pip": {"packages": ["sample==1.0"]}});
    maker.install(&plan("sample", source.clone(), json!([])), None).unwrap();
    assert_eq!(ended(&maker)["rc"], json!(0));
    maker.make_copy(&plan("sample", source.clone(), json!([]))).unwrap();
    let status = made(&maker);
    assert_eq!(status["rc"], json!(0), "{status}");
    let (wheels, bytes) = piece(&maker, &status, "wheels.tar");
    assert!(wheels["count"].as_u64().is_some_and(|count| count >= 1), "{wheels}");
    assert!(wheels["python"].as_str().is_some_and(|python| python.starts_with('3')), "the Python they are for: {wheels}");
    assert!(lines(&status).iter().any(|line| line.contains("packages at exact versions")), "from the venv as installed");
    assert_eq!(status["wheels"], json!({"state": "held", "left": []}), "every package of the venv is in its wheels");
    std::fs::remove_dir_all(test.path.join("wheels")).unwrap();
    let stand_in = controller(vec![(wheels["sha256"].as_str().unwrap().to_string(), bytes)]);
    let installer = installs_of(&test.path.join("other"), Arc::new(SystemCommands), environment, stand_in.address());
    let mut body = plan("sample", source, json!([]));
    body.insert("copy".to_string(), handed(&[&wheels]));
    installer.install(&body, None).unwrap();
    let status = ended(&installer);
    assert_eq!(status["rc"], json!(0), "the index has nothing, and the copy's wheels served: {status}");
    let folder = test.path.join("other/engines/sample/1.0");
    let answer =
        sh(&folder, &super::super::tests::environment(&test.path), "venv/bin/python -c 'import sample; print(sample.ANSWER)'");
    assert_eq!(answer, "42");
    assert!(lines(&status).iter().any(|line| line.contains("--no-index --find-links")), "the copy's wheels alone, first");
    assert!(!folder.join(".caravan-wheels").exists(), "the wheels are no part of the version: they go when the install ends");
}

#[test]
fn a_version_with_nothing_for_a_scout_to_make_says_so_and_no_piece_is_served() {
    let test = TestFolder::new("copy-nothing");
    let maker = installs(&test.path, Arc::new(SystemCommands), environment(&test.path));
    let source = json!({"archive": {"url": "https://example.org/e.tar.gz", "sha256": "a".repeat(64), "version": "1"}});
    maker.make_copy(&plan("packed", source, json!([]))).unwrap();
    let status = made(&maker);
    assert_eq!((status["rc"].clone(), status["pieces"].clone()), (json!(0), json!([])), "{status}");
    assert!(lines(&status).iter().any(|line| line.starts_with("nothing for a scout to make")), "{status}");
    let why = "packed@1 is not installed whole on this machine, and its source is no pip packages: nothing here says which Python \
               packages it takes";
    assert_eq!(status["wheels"], json!({"state": "unsaid", "why": why}), "#323: no machine said which wheels the version takes");
    assert_eq!(maker.copy_piece("wheels.tar").unwrap_err().status, 404);
    assert_eq!(maker.make_copy(&Map::new()).unwrap_err().status, 400, "a copy of no plan");
    assert_eq!(maker.copy_done().unwrap()["removed"], json!(true));
    assert_eq!(maker.copy_done().unwrap()["removed"], json!(false), "negative: nothing left to let go");
}
