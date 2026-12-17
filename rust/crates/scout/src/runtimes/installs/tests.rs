//! The installer on this machine's own `git`, `tar` and `python3`, with no network: a repository in a folder of the test, an archive the
//! test made and serves itself, a wheel the test built, found by pip in a folder.

use super::*;
use crate::commands::{NoAnswer, Ran, SystemCommands};
use crate::tests::{HandClock, StandIn, TestFolder};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

/// What every command of a test runs with: the machine's `PATH` to find its tools, and a home of the test's own, so that no `~/.gitconfig`
/// or pip setting of the machine's owner reaches it.
pub(super) fn environment(home: &Path) -> BTreeMap<String, String> {
    let mut environment = BTreeMap::new();
    // absent-ok: a test machine with no PATH finds no tool, and the test says which.
    environment.insert("PATH".to_string(), std::env::var("PATH").unwrap_or_default());
    environment.insert("HOME".to_string(), home.display().to_string());
    environment.insert("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string());
    environment
}

pub(super) fn installs(home: &Path, commands: Arc<dyn Commands>, environment: BTreeMap<String, String>) -> EngineInstalls {
    installs_of(home, commands, environment, "")
}

/// The installer of a scout paired with the controller at `controller` ("" for none), its fleet token `fleet`.
pub(super) fn installs_of(
    home: &Path,
    commands: Arc<dyn Commands>,
    environment: BTreeMap<String, String>,
    controller: &str,
) -> EngineInstalls {
    std::fs::create_dir_all(home).unwrap();
    let file = home.join("scout-config.json");
    std::fs::write(&file, json!({"controllerUrl": controller, "controllerToken": "fleet"}).to_string()).unwrap();
    let config = Arc::new(ScoutConfig::load(&file).unwrap());
    let clock = HandClock::at(1_795_000_000);
    EngineInstalls::new(&home.join("engines"), commands, Arc::new(HttpClient::new()), clock, environment, config, None)
}

pub(super) fn sh(folder: &Path, environment: &BTreeMap<String, String>, line: &str) -> String {
    let ran = Command::new("sh").args(["-c", line]).current_dir(folder).env_clear().envs(environment).output().unwrap();
    assert!(ran.status.success(), "{line}: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8_lossy(&ran.stdout).trim().to_string()
}

/// A repository with one file and the tag `v1`; its commit.
pub(super) fn repository(at: &Path, environment: &BTreeMap<String, String>) -> String {
    std::fs::create_dir_all(at).unwrap();
    sh(at, environment, "git init -q && echo 'echo serving' > serve.sh && git add serve.sh");
    sh(at, environment, "git -c user.name=t -c user.email=t@example.org commit -q -m one && git tag v1");
    sh(at, environment, "git rev-parse HEAD")
}

pub(super) fn ended(installs: &EngineInstalls) -> Value {
    for _ in 0..1200 {
        let status = installs.status();
        if status.get("done") == Some(&json!(true)) {
            return status;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("the install did not end: {}", installs.status());
}

pub(super) fn plan(engine: &str, source: Value, install: Value) -> Map<String, Value> {
    let mut body = Map::new();
    body.insert("plan".to_string(), json!({"engine": engine, "source": source, "install": install}));
    body
}

pub(super) fn listed(installs: &EngineInstalls) -> Vec<Value> {
    installs.installed().as_array().cloned().unwrap()
}

#[test]
fn a_repository_is_installed_at_its_pinned_commit_listed_and_removed_alone() {
    let test = TestFolder::new("install-git");
    let environment = environment(&test.path);
    let commit = repository(&test.path.join("repo"), &environment);
    let installs = installs(&test.path, Arc::new(SystemCommands), environment);
    assert_eq!(installs.installed(), Value::Null, "before the first look nothing is known, which is not an empty shelf");
    let source = json!({"git": {"url": format!("file://{}", test.path.join("repo").display()), "tag": "v1", "commit": commit}});
    let steps = json!([{"run": "sh serve.sh > built.txt", "say": "build it"}]);
    let started = installs.install(&plan("sample", source, steps), None).unwrap();
    assert_eq!((started.get("running"), started.get("tag")), (Some(&json!(true)), Some(&json!("sample@v1"))));
    let status = ended(&installs);
    assert_eq!(status.get("rc"), Some(&json!(0)), "{status}");
    let lines = status.get("lines").and_then(Value::as_array).cloned().unwrap();
    assert!(lines.contains(&json!(format!("the tag v1 is at {commit}, the pinned commit"))), "{lines:?}");
    assert!(lines.contains(&json!("# build it")) && lines.contains(&json!("$ sh -c sh serve.sh > built.txt")), "{lines:?}");
    let folder = test.path.join("engines/sample/v1");
    assert_eq!(std::fs::read_to_string(folder.join("built.txt")).unwrap(), "serving\n", "the step ran in the version's folder");
    let rows = listed(&installs);
    let [row] = rows.as_slice() else { panic!("{rows:?}") };
    assert_eq!(
        (row["engine"].clone(), row["version"].clone(), row["state"].clone()),
        (json!("sample"), json!("v1"), json!("installed"))
    );
    assert_eq!((row["commit"].clone(), row["path"].clone()), (json!(commit), json!(folder.display().to_string())));
    assert!(row["sizeBytes"].as_u64().is_some_and(|size| size > 0), "{row}");
    assert_eq!(row["source"]["git"]["tag"], json!("v1"));
    let again = installs.install(&plan("sample", row["source"].clone(), json!([])), None).err().unwrap();
    assert_eq!((again.status, again.message.contains("is installed already")), (409, true), "{}", again.message);
    let removed = installs.uninstall("sample", "v1", &[], None).unwrap();
    assert_eq!(
        (removed.get("installed"), removed.get("removed")),
        (Some(&json!([])), Some(&json!(folder.display().to_string())))
    );
    assert!(!folder.exists() && test.path.join("engines/sample").is_dir(), "the version's folder goes, and nothing else");
    assert_eq!(installs.uninstall("sample", "v1", &[], None).err().map(|error| error.status), Some(404));
}

#[test]
fn a_moved_tag_checks_nothing_out_and_says_so_and_a_new_install_clears_what_it_left() {
    let test = TestFolder::new("install-moved");
    let environment = environment(&test.path);
    let commit = repository(&test.path.join("repo"), &environment);
    let installs = installs(&test.path, Arc::new(SystemCommands), environment);
    let url = format!("file://{}", test.path.join("repo").display());
    let pinned = "0123456789abcdef0123456789abcdef01234567";
    installs.install(&plan("sample", json!({"git": {"url": url, "tag": "v1", "commit": pinned}}), json!([])), None).unwrap();
    let status = ended(&installs);
    let error = status.get("error").and_then(Value::as_str).unwrap();
    assert_eq!(status.get("rc"), Some(&json!(-1)));
    assert_eq!(error, format!("the tag v1 is at {commit}, the package pins {pinned}: the tag moved, nothing was checked out"));
    let folder = test.path.join("engines/sample/v1");
    assert!(!folder.join("serve.sh").exists(), "nothing of the moved tag is in the folder");
    let rows = listed(&installs);
    assert_eq!((rows[0]["state"].clone(), rows[0]["error"].clone()), (json!("failed"), json!(error)));
    installs.install(&plan("sample", json!({"git": {"url": url, "tag": "v1", "commit": commit}}), json!([])), None).unwrap();
    assert_eq!(ended(&installs).get("rc"), Some(&json!(0)));
    assert!(folder.join("serve.sh").exists());
    assert_eq!(listed(&installs)[0]["state"], json!("installed"));
}

/// An archive of `folder` made by `tar`, served at `/engine.tar.gz`; the server, and the archive's checksum.
pub(super) fn served_archive(folder: &Path, environment: &BTreeMap<String, String>) -> (StandIn, String) {
    sh(folder, environment, "tar -czf ../engine.tar.gz .");
    let bytes = std::fs::read(folder.with_file_name("engine.tar.gz")).unwrap();
    let mut digest = net::Sha256::new();
    digest.update(&bytes);
    let server = StandIn::serving(move |head| {
        if head.starts_with("GET /engine.tar.gz ") {
            StandIn::answer("200 OK", &bytes)
        } else {
            StandIn::answer("404 Not Found", b"no")
        }
    });
    (server, digest.hex())
}

#[test]
fn an_archive_is_unpacked_only_under_its_checksum() {
    let test = TestFolder::new("install-archive");
    let environment = environment(&test.path);
    let release = test.path.join("release");
    std::fs::create_dir_all(release.join("bin")).unwrap();
    std::fs::write(release.join("bin/engine"), "#!/bin/sh\necho engine\n").unwrap();
    // 300 000 bytes no packer shrinks: the download says a measure that is not nought.
    let mut seed = 0x2545_f491_u64;
    let blob: Vec<u8> = (0..300_000)
        .map(|_| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 56) as u8
        })
        .collect();
    std::fs::write(release.join("blob"), &blob).unwrap();
    let (server, sha256) = served_archive(&release, &environment);
    let length = std::fs::metadata(test.path.join("engine.tar.gz")).unwrap().len();
    let installs = installs(&test.path, Arc::new(SystemCommands), environment);
    let url = format!("{}/engine.tar.gz", server.address());
    let wrong = "0".repeat(64);
    installs
        .install(&plan("packed", json!({"archive": {"url": url, "sha256": wrong, "version": "b1"}}), json!([])), None)
        .unwrap();
    let status = ended(&installs);
    let folder = test.path.join("engines/packed/b1");
    let error = status.get("error").and_then(Value::as_str).unwrap();
    assert_eq!(error, format!("the archive's SHA-256 is {sha256}, the package pins {wrong}: nothing was unpacked"));
    assert_eq!(status["rc"], json!(-1), "a check of the scout's own ends the job with -1");
    assert!(!folder.join("bin").exists() && !folder.join(".caravan-download").exists(), "nothing unpacked, nothing kept");
    let mib = length as f64 / f64::from(1u32 << 20);
    let fetched: Vec<Value> = status["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|line| line.as_str().unwrap().starts_with("fetched "))
        .cloned()
        .collect();
    assert_eq!(
        fetched,
        [json!(format!("fetched {mib:.1} MiB of {mib:.1} MiB"))],
        "under 64 MiB a download says its measure once, at its end"
    );
    installs
        .install(&plan("packed", json!({"archive": {"url": url, "sha256": sha256, "version": "b1"}}), json!([])), None)
        .unwrap();
    assert_eq!(ended(&installs).get("rc"), Some(&json!(0)), "{}", installs.status());
    assert_eq!(std::fs::read_to_string(folder.join("bin/engine")).unwrap(), "#!/bin/sh\necho engine\n");
    assert!(!folder.join(".caravan-download").exists(), "the download goes once it is unpacked");
    assert_eq!(listed(&installs)[0]["state"], json!("installed"));
    assert!(listed(&installs)[0].get("commit").is_none(), "an archive is at no commit");
    let since = installs.status_since(0);
    let lines = since["lines"].as_array().cloned().unwrap();
    assert_eq!(since["next"], json!(lines.len()), "the reader reads on from where the job stands");
    assert_eq!(lines.last(), Some(&json!(format!("installed packed@b1 in {}", folder.display()))));
    let slim = installs.status_slim();
    assert_eq!((slim["tag"].clone(), slim["lastLine"].clone()), (json!("packed@b1"), lines.last().cloned().unwrap()));
}

#[test]
fn an_archive_whose_link_leaves_its_folder_is_not_unpacked() {
    let test = TestFolder::new("install-escape");
    let environment = environment(&test.path);
    let release = test.path.join("release");
    std::fs::create_dir_all(&release).unwrap();
    std::os::unix::fs::symlink("../../../outside", release.join("away")).unwrap();
    let (server, sha256) = served_archive(&release, &environment);
    let installs = installs(&test.path, Arc::new(SystemCommands), environment);
    let url = format!("{}/engine.tar.gz", server.address());
    installs
        .install(&plan("packed", json!({"archive": {"url": url, "sha256": sha256, "version": "b1"}}), json!([])), None)
        .unwrap();
    let status = ended(&installs);
    assert!(status["error"].as_str().unwrap().starts_with("unsafe engine archive link"), "{status}");
    assert_eq!(status["rc"], json!(-1));
    assert!(std::fs::symlink_metadata(test.path.join("engines/packed/b1/away")).is_err(), "nothing was unpacked");
}

/// `bytes` served at `/engine.tar.gz`, and their checksum.
pub(super) fn served(bytes: Vec<u8>) -> (StandIn, String) {
    let mut digest = net::Sha256::new();
    digest.update(&bytes);
    let server = StandIn::serving(move |head| {
        if head.starts_with("GET /engine.tar.gz ") {
            StandIn::answer("200 OK", &bytes)
        } else {
            StandIn::answer("404 Not Found", b"no")
        }
    });
    (server, digest.hex())
}

/// A file beside the source (#225, `[[fetch]]`): into the version's folder under its name before the first step, kept only at its pinned
/// SHA-256; a file of another sum is not kept, and a name the source has already is not written over.
#[test]
fn a_file_beside_the_source_lands_under_its_name_before_the_steps_only_at_its_pin() {
    let test = TestFolder::new("install-fetch");
    let environment = environment(&test.path);
    let commit = repository(&test.path.join("repo"), &environment);
    let (server, sha256) = served(b"kernels of the release".to_vec());
    let installs = installs(&test.path, Arc::new(SystemCommands), environment);
    let source = json!({"git": {"url": format!("file://{}", test.path.join("repo").display()), "tag": "v1", "commit": commit}});
    let url = format!("{}/engine.tar.gz", server.address());
    let with = |engine: &str, name: &str, sum: &str| {
        let mut body = plan(engine, source.clone(), json!([{"run": format!("cat {name} > seen.txt")}]));
        body["plan"]["fetch"] = json!([{"url": url, "sha256": sum, "name": name, "say": "the kernels"}]);
        body
    };
    installs.install(&with("kept", "kernels.bin", &sha256), None).unwrap();
    let status = ended(&installs);
    assert_eq!(status["rc"], json!(0), "{status}");
    let folder = test.path.join("engines/kept/v1");
    assert_eq!(std::fs::read_to_string(folder.join("seen.txt")).unwrap(), "kernels of the release", "the step read the file");
    let lines = status["lines"].as_array().cloned().unwrap();
    let said = lines.iter().position(|line| line == "kernels.bin: its SHA-256 is the pinned one");
    let step = lines.iter().position(|line| line == "$ sh -c cat kernels.bin > seen.txt");
    assert!(said.is_some_and(|said| step.is_some_and(|step| said < step)), "kept before the first step: {lines:?}");
    assert!(lines.contains(&json!("# the kernels")) && !folder.join(".caravan-download").exists(), "{lines:?}");
    installs.install(&with("wrong", "kernels.bin", &"0".repeat(64)), None).unwrap();
    let status = ended(&installs);
    assert_eq!(
        status["error"],
        json!(format!("kernels.bin: its SHA-256 is {sha256}, the package pins {}: it was not kept", "0".repeat(64)))
    );
    let wrong = test.path.join("engines/wrong/v1");
    assert!(!wrong.join("kernels.bin").exists() && !wrong.join(".caravan-download").exists(), "negative: nothing of it is kept");
    installs.install(&with("over", "serve.sh", &sha256), None).unwrap();
    let status = ended(&installs);
    assert_eq!(status["error"], json!("serve.sh is in the source already: a file beside it is not written over"));
    assert_eq!(std::fs::read_to_string(test.path.join("engines/over/v1/serve.sh")).unwrap(), "echo serving\n");
}

#[test]
fn what_tar_does_not_unpack_and_an_archive_that_does_not_come_end_the_install_in_words() {
    let test = TestFolder::new("install-not-archives");
    let installs = installs(&test.path, Arc::new(SystemCommands), environment(&test.path));
    let mut cut = b"\x1f\x8b\x08\x00".to_vec();
    cut.extend_from_slice(b"no more of a gzip than its head");
    let cases = [
        (b"<html>a page, not a release</html>".to_vec(), "/engine.tar.gz", "not an archive tar unpacks"),
        (cut, "/engine.tar.gz", "tar cannot list the archive"),
        (b"x".to_vec(), "/gone.tar.gz", "the archive was not fetched: HTTP Error 404: Not Found"),
    ];
    for (at, (bytes, path, said)) in cases.into_iter().enumerate() {
        let (server, sha256) = served(bytes);
        let version = format!("b{at}");
        let source = json!({"archive": {"url": format!("{}{path}", server.address()), "sha256": sha256, "version": version}});
        installs.install(&plan("packed", source, json!([])), None).unwrap();
        let status = ended(&installs);
        assert_eq!((status["rc"].clone(), status["error"].clone()), (json!(-1), json!(said)), "{status}");
        assert_eq!(listed(&installs).iter().find(|row| row["version"] == json!(version)).unwrap()["state"], json!("failed"));
    }
}

#[test]
fn an_archive_is_what_tar_unpacks() {
    let mut tar = vec![0u8; 512];
    tar[257..262].copy_from_slice(b"ustar");
    for head in [&b"\x1f\x8b\x08"[..], b"BZh91AY", b"\xfd7zXZ\x00\x00", b"\x28\xb5\x2f\xfd\x00", &tar] {
        assert_eq!(ArchiveKind::check(head), Ok(()), "{head:?}");
    }
    assert!(ArchiveKind::check(b"PK\x03\x04rest").unwrap_err().starts_with("a zip archive"));
    assert_eq!(ArchiveKind::check(b"<html>"), Err("not an archive tar unpacks".to_string()));
    assert_eq!(ArchiveKind::check(b""), Err("not an archive tar unpacks".to_string()));
}

/// A machine whose tools say what the test wrote: `nvidia-smi` and `python3`.
struct ToolsSay(Vec<(&'static str, Option<&'static str>)>);

impl Commands for ToolsSay {
    fn run(&self, argv: &[&str], _timeout: Duration) -> Result<Ran, NoAnswer> {
        let line = argv.join(" ");
        match self.0.iter().find(|(asked, _)| line == *asked) {
            Some((_, Some(said))) => Ok(Ran { code: Some(0), stdout: (*said).to_string(), stderr: String::new() }),
            Some((_, None)) => Ok(Ran { code: Some(1), stdout: String::new(), stderr: "no".to_string() }),
            None => Err(NoAnswer::NotFound),
        }
    }
}

#[test]
fn what_the_machine_lacks_is_named_and_nothing_is_installed() {
    let test = TestFolder::new("install-needs");
    let tools = ToolsSay(vec![
        ("nvidia-smi", Some("| NVIDIA-SMI 535.1   Driver Version: 535.1   CUDA Version: 12.2 |")),
        ("python3 --version", Some("Python 3.8.10")),
        ("python3 -c import venv, ensurepip", None),
    ]);
    let installs = installs(&test.path, Arc::new(tools), environment(&test.path));
    let mut body = plan("sample", json!({"pip": {"packages": ["sample==1.0"]}}), json!([]));
    body["plan"]["needs"] =
        json!({"tools": ["no-such-tool-here"], "cuda": "12.4", "python": "3.10", "notes": "a compiler for its kernels"});
    let refused = installs.install(&body, None).err().unwrap();
    assert_eq!(refused.status, 409);
    assert_eq!(
        refused.message,
        "this machine lacks what sample@1.0 needs: no-such-tool-here (not on the PATH); CUDA 12.4 or newer (the driver says 12.2); \
         Python 3.10 or newer (python3 says 3.8.10); a venv of python3 (it has no venv or ensurepip: on Debian, the python3-venv package). \
         Its owner installs that; the scout does not. The package says too: a compiler for its kernels"
    );
    assert!(!test.path.join("engines").exists(), "nothing was made");
    let silent = installs_with(&test.path, ToolsSay(vec![]));
    let mut body = plan("sample", json!({"git": {"url": "https://x/e.git", "tag": "v1", "commit": "0".repeat(40)}}), json!([]));
    body["plan"]["needs"] = json!({"cuda": "12.4"});
    let refused = silent.install(&body, None).err().unwrap();
    assert!(refused.message.contains("CUDA 12.4 or newer (no NVIDIA driver answered)"), "{}", refused.message);
    assert!(NeedsCheck::on_path("sh", "/no/such/folder:/bin:/usr/bin") && !NeedsCheck::on_path("sh", "/no/such/folder"));
    let refused = silent.install(&Map::new(), None).err().unwrap();
    assert_eq!((refused.status, refused.message.starts_with("plan is required")), (400, true));
}

#[test]
fn each_need_is_asked_on_its_own() {
    let test = TestFolder::new("install-needs-alone");
    let plan = |source: Value, needs: Value| {
        let mut body = plan("sample", source, json!([]));
        body["plan"]["needs"] = needs;
        EnginePlan::read(&body["plan"]).unwrap()
    };
    let pip = || json!({"pip": {"packages": ["sample==1.0"]}});
    let git = || json!({"git": {"url": "https://x/e.git", "tag": "v1", "commit": "0".repeat(40)}});
    // python3 answers its version and has no venv.
    let tools = ToolsSay(vec![("python3 --version", Some("Python 3.8.10")), ("python3 -c import venv, ensurepip", None)]);
    let needs = NeedsCheck::new(Arc::new(tools));
    let path = std::env::var("PATH").unwrap();
    let no_python = "/no/such/folder".to_string();
    assert_eq!(
        needs.missing(&plan(pip(), json!({})), &path),
        ["a venv of python3 (it has no venv or ensurepip: on Debian, the python3-venv package)"],
        "a pip source makes a venv, whatever Python the package asks"
    );
    assert_eq!(
        needs.missing(&plan(git(), json!({"python": "3.10"})), &path),
        ["Python 3.10 or newer (python3 says 3.8.10)"],
        "a source of another kind is asked its Python, and makes no venv"
    );
    assert_eq!(needs.missing(&plan(git(), json!({})), &path), Vec::<String>::new(), "nothing asked, nothing missing");
    let new_enough = NeedsCheck::new(Arc::new(ToolsSay(vec![
        ("nvidia-smi", Some("| Driver Version: 580.1   CUDA Version: 12.8 |")),
        ("python3 --version", Some("Python 3.12.3")),
        ("python3 -c import venv, ensurepip", Some("")),
    ])));
    let asked = json!({"cuda": "12.4", "python": "3.10"});
    assert_eq!(new_enough.missing(&plan(pip(), asked.clone()), &path), Vec::<String>::new(), "newer than asked is enough");
    assert_eq!(new_enough.missing(&plan(git(), asked), &path), Vec::<String>::new());
    assert_eq!(
        needs.missing(&plan(pip(), json!({"python": "3.10"})), &no_python),
        ["python3 (not on the PATH)"],
        "no python3 at all is said once, not with a version it cannot say"
    );
    let folder = test.path.join("bin");
    std::fs::create_dir_all(folder.join("tool-folder")).unwrap();
    std::fs::write(folder.join("plain-file"), "not a program").unwrap();
    let folders = folder.display().to_string();
    assert!(!NeedsCheck::on_path("plain-file", &folders), "a file that does not run is no program");
    assert!(!NeedsCheck::on_path("tool-folder", &folders), "a folder is no program");
    assert!(!NeedsCheck::on_path(&folder.join("plain-file").display().to_string(), ""), "nor by its own path");
}

#[test]
fn the_watch_looks_again_and_its_first_pass_looks_at_nothing() {
    let test = TestFolder::new("install-watch");
    let installs = Arc::new(installs_with(&test.path, ToolsSay(vec![])));
    let folder = test.path.join("engines/sample/v1");
    std::fs::create_dir_all(&folder).unwrap();
    EngineShelf::write_mark(&folder, &json!({"engine": "sample", "version": "v1", "state": "installed"})).unwrap();
    EngineInstalls::watch(&installs, Duration::from_millis(400));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(installs.installed(), Value::Null, "the first look is the start's: the watch's first pass looks at nothing");
    for _ in 0..200 {
        if installs.installed() != Value::Null {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(listed(&installs)[0]["version"], json!("v1"), "the next pass looks");
}

fn installs_with(home: &Path, tools: ToolsSay) -> EngineInstalls {
    installs(home, Arc::new(tools), environment(home))
}

#[test]
fn a_cell_on_a_version_keeps_it_and_a_folder_not_the_installers_is_left_alone() {
    let test = TestFolder::new("install-kept");
    let installs = installs_with(&test.path, ToolsSay(vec![]));
    let folder = test.path.join("engines/sample/v1");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(test.path.join("engines/vllm/bin")).unwrap();
    installs.look();
    assert_eq!(installs.installed(), json!([]), "folders with no mark are nobody's versions");
    let refused = installs.uninstall("sample", "v1", &[], None).err().unwrap();
    assert_eq!((refused.status, refused.message.ends_with("is not the installer's: it is not removed here")), (409, true));
    let body = plan("sample", json!({"git": {"url": "https://x/e.git", "tag": "v1", "commit": "0".repeat(40)}}), json!([]));
    let refused = installs.install(&body, None).err();
    assert!(
        refused.is_some_and(|error| error.status == 409 && error.message.contains("is not the installer's")),
        "not overwritten"
    );
    EngineShelf::write_mark(&folder, &json!({"engine": "sample", "version": "v1", "state": "installed"})).unwrap();
    let cell = RunningCell {
        id: "c22007".to_string(),
        model: "held.gguf".to_string(),
        command_lines: vec![format!("{}/venv/bin/python server.py --port 22007", folder.display())],
    };
    let refused = installs.uninstall("sample", "v1", &[cell], None).err().unwrap();
    assert_eq!((refused.status, refused.message.as_str()), (409, "the cell c22007 (held.gguf) runs on sample@v1: stop it first"));
    assert!(folder.is_dir());
    let refused = installs.uninstall("..", "v1", &[], None).err().unwrap();
    assert_eq!(refused.status, 400, "a word that leaves the shelf");
}

#[test]
fn a_cell_runs_on_a_version_when_a_command_line_names_a_path_in_it() {
    let folder = PathBuf::from("/home/u/engines/sample/v1");
    let cell = |line: &str| RunningCell { id: "c1".to_string(), model: String::new(), command_lines: vec![line.to_string()] };
    for runs in [
        "/home/u/engines/sample/v1/venv/bin/python serve.py",
        "server --lib=/home/u/engines/sample/v1/lib",
        "env LD_LIBRARY_PATH=/usr/lib:/home/u/engines/sample/v1/lib server",
        "cd /home/u/engines/sample/v1",
        "server '/home/u/engines/sample/v1/bin/x'",
    ] {
        assert!(cell(runs).runs_in(&folder), "{runs}");
    }
    for stays in
        ["/home/u/engines/sample/v10/bin/x", "/home/u/engines/sample/v1.bak/x", "/home/u/engines/sample/v", "llama-server -m x"]
    {
        assert!(!cell(stays).runs_in(&folder), "{stays}");
    }
}

#[test]
fn the_running_cells_are_read_off_the_views_with_every_process_of_theirs() {
    let views = [
        json!({"id": "c1", "running": true, "pid": 10, "pids": [11, 12], "modelPath": "/lib/models/held.gguf"}),
        json!({"id": "c2", "running": false, "pid": 20}),
        json!({"id": "c3", "running": true, "pid": 30}),
    ];
    let cells = RunningCell::of_views(&views, |pid| format!("line of {pid}"));
    let read: Vec<(String, String, Vec<String>)> =
        cells.into_iter().map(|cell| (cell.id, cell.model, cell.command_lines)).collect();
    let lines = |pids: &[i64]| pids.iter().map(|pid| format!("line of {pid}")).collect::<Vec<_>>();
    assert_eq!(
        read,
        [("c1".to_string(), "held.gguf".to_string(), lines(&[10, 11, 12])), ("c3".to_string(), String::new(), lines(&[30]))],
        "a stopped cell runs on nothing; a cell with no model is named alone"
    );
}

#[test]
fn a_mark_left_installing_is_interrupted_and_one_that_does_not_read_is_said_so() {
    let test = TestFolder::new("install-marks");
    let shelf = EngineShelf::new(test.path.join("engines"));
    for (version, mark) in [("v1", "{\"state\": \"installing\"}"), ("v2", "not json"), ("v3", "{\"state\": \"sideways\"}")] {
        let folder = shelf.folder("sample", version);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(EngineShelf::MARK), mark).unwrap();
    }
    for hidden in [shelf.folder("sample", ".v4"), test.path.join("engines/.cache/v1")] {
        std::fs::create_dir_all(&hidden).unwrap();
        std::fs::write(hidden.join(EngineShelf::MARK), "{\"state\": \"installed\"}").unwrap();
    }
    std::fs::write(test.path.join("engines/sample/v5"), "a file, not a folder").unwrap();
    shelf.look(Some("sample@v1"));
    assert_eq!(shelf.listing()[0]["state"], json!("installing"), "the install that runs now");
    shelf.look(None);
    let states: Vec<Value> = shelf.listing().as_array().unwrap().iter().map(|row| row["state"].clone()).collect();
    assert_eq!(states, [json!("interrupted"), json!("unreadable"), json!("unreadable")]);
}

/// A wheel of one module, `sample-1.0`, in `folder`: what pip installs with no index.
pub(super) fn wheel(folder: &Path, environment: &BTreeMap<String, String>) {
    std::fs::create_dir_all(folder).unwrap();
    let script = "import zipfile\n\
        with zipfile.ZipFile('sample-1.0-py3-none-any.whl', 'w') as w:\n\
        \x20   w.writestr('sample.py', 'ANSWER = 42\\n')\n\
        \x20   w.writestr('sample-1.0.dist-info/METADATA', 'Metadata-Version: 2.1\\nName: sample\\nVersion: 1.0\\n')\n\
        \x20   w.writestr('sample-1.0.dist-info/WHEEL', 'Wheel-Version: 1.0\\nGenerator: test\\nRoot-Is-Purelib: true\\nTag: py3-none-any\\n')\n\
        \x20   w.writestr('sample-1.0.dist-info/RECORD', '')\n";
    std::fs::write(folder.join("make.py"), script).unwrap();
    sh(folder, environment, "python3 make.py");
}

#[test]
fn packages_of_exact_versions_go_into_a_venv_of_the_engines_own() {
    let test = TestFolder::new("install-pip");
    let mut environment = environment(&test.path);
    wheel(&test.path.join("wheels"), &environment);
    environment.insert("PIP_NO_INDEX".to_string(), "1".to_string());
    environment.insert("PIP_FIND_LINKS".to_string(), test.path.join("wheels").display().to_string());
    let installs = installs(&test.path, Arc::new(SystemCommands), environment.clone());
    installs.install(&plan("sample", json!({"pip": {"packages": ["sample==1.0"]}}), json!([])), None).unwrap();
    let status = ended(&installs);
    assert_eq!(status.get("rc"), Some(&json!(0)), "{status}");
    let folder = test.path.join("engines/sample/1.0");
    assert_eq!(sh(&folder, &environment, "venv/bin/python -c 'import sample; print(sample.ANSWER)'"), "42");
    assert_eq!(listed(&installs)[0]["source"], json!({"pip": {"packages": ["sample==1.0"]}}));
}

/// The commands of an install's log, `{home}` for the version's folder: what the page shows before the install (`EnginePlan::said`,
/// #224) is held to them.
fn ran(status: &Value, folder: &Path) -> Vec<String> {
    let lines = status.get("lines").and_then(Value::as_array).cloned().unwrap();
    let home = folder.display().to_string();
    lines
        .iter()
        .filter_map(Value::as_str)
        .filter(|line| line.starts_with("$ "))
        .map(|line| line.replace(&home, "{home}"))
        .collect()
}

/// What the page says a scout will run is what it runs: the same commands, in the same order, for a repository and for pip packages.
#[test]
fn the_commands_said_before_an_install_are_the_ones_it_runs() {
    let test = TestFolder::new("install-said");
    let mut environment = environment(&test.path);
    let commit = repository(&test.path.join("repo"), &environment);
    wheel(&test.path.join("wheels"), &environment);
    environment.insert("PIP_NO_INDEX".to_string(), "1".to_string());
    environment.insert("PIP_FIND_LINKS".to_string(), test.path.join("wheels").display().to_string());
    let installs = installs(&test.path, Arc::new(SystemCommands), environment);
    let url = format!("file://{}", test.path.join("repo").display());
    let cases = [
        ("repo", json!({"git": {"url": url, "tag": "v1", "commit": commit}}), "v1"),
        ("wheel", json!({"pip": {"packages": ["sample==1.0"]}}), "1.0"),
    ];
    for (engine, source, version) in cases {
        let body = plan(engine, source, json!([{"run": "echo built > built.txt", "say": "build it"}]));
        let said: Vec<String> = EnginePlan::read(body.get("plan").unwrap())
            .unwrap()
            .said()
            .into_iter()
            .filter(|line| line.starts_with("$ "))
            .collect();
        installs.install(&body, None).unwrap();
        let status = ended(&installs);
        assert_eq!(status.get("rc"), Some(&json!(0)), "{engine}: {status}");
        assert_eq!(ran(&status, &test.path.join("engines").join(engine).join(version)), said, "{engine}: said is run");
    }
}

/// An engine installed before it had a package keeps its home in its own folder under the root: `~/engines/basalt/releases` and a lock
/// file, a venv that is `~/engines/moonshine` itself. A version installed beside it would mix the two installs, and removing the old one
/// would take the version with it (the conflict !747 named): the install is refused before anything runs, naming what stands there.
#[test]
fn a_version_is_not_installed_where_the_engine_s_home_of_before_stands() {
    let test = TestFolder::new("install-old-home");
    let environment = environment(&test.path);
    let commit = repository(&test.path.join("repo"), &environment);
    let installs = installs(&test.path, Arc::new(SystemCommands), environment);
    let source = json!({"git": {"url": format!("file://{}", test.path.join("repo").display()), "tag": "v1", "commit": commit}});
    let engine = test.path.join("engines/sample");
    std::fs::create_dir_all(engine.join("releases")).unwrap();
    std::fs::write(engine.join(".install.lock"), "").unwrap();
    let refused = installs.install(&plan("sample", source.clone(), json!([])), None).err().unwrap();
    assert_eq!(refused.status, 409);
    assert!(
        refused.message.starts_with(&format!("{} is an install of before", engine.join(".install.lock").display())),
        "the first of what stands there, by name: {}",
        refused.message
    );
    assert!(!engine.join("v1").exists(), "nothing of the version was made");
    std::fs::remove_file(engine.join(".install.lock")).unwrap();
    let refused = installs.install(&plan("sample", source.clone(), json!([])), None).err().unwrap();
    assert!(refused.message.contains("releases is an install of before"), "a folder with no mark: {}", refused.message);
    std::fs::remove_dir_all(engine.join("releases")).unwrap();
    std::fs::create_dir_all(engine.join(".old")).unwrap();
    EngineShelf::write_mark(&engine.join(".old"), &json!({"state": "installed"})).unwrap();
    let refused = installs.install(&plan("sample", source.clone(), json!([])), None).err().unwrap();
    assert!(
        refused.message.contains(".old is an install of before"),
        "a hidden folder is no version, marked or not: {}",
        refused.message
    );
    std::fs::remove_dir_all(engine.join(".old")).unwrap();
    installs.install(&plan("sample", source.clone(), json!([])), None).unwrap();
    assert_eq!(ended(&installs).get("rc"), Some(&json!(0)), "negative: the folder emptied, the version goes in");
    let mut other = source;
    other["git"]["tag"] = json!("v2");
    let beside = installs.install(&plan("sample", other, json!([])), None);
    assert!(
        beside.is_ok(),
        "negative: a version beside a version is no home of before: {:?}",
        beside.err().map(|error| error.message)
    );
    // The tag is not in the repository: the job ends failed, and its folder stays the installer's, marked so.
    assert_ne!(ended(&installs).get("rc"), Some(&json!(0)));
}

/// Issue #321: each step of an install runs in the memory scope a start of no promise gets on its machine — the rule of #316 — and is told
/// the scope's ceiling (`CARAVAN_MEMORY_MAX_MIB`), so a build can size its jobs by it; a machine with less than a GiB free refuses the step
/// in words, and nothing ran. A build of llama.cpp with a job per core beside Basalt would otherwise wake the kernel's OOM killer, which
/// takes Basalt, as two starts of no promise did on 2026-11-30.
#[test]
fn each_install_step_is_held_in_the_memory_a_start_of_no_promise_gets() {
    use crate::cells::table::CellTable;
    use crate::models::files::SplitGguf;
    use crate::process::{HostProcesses, LogPatterns, MemoryScope, ProcessParts};
    use crate::runtimes::engine_ram::EngineRam;
    use crate::tests::ScopesHere;
    use os::clock::{Clock, SystemClock};

    let test = TestFolder::new("install-held");
    let mut environment = environment(&test.path);
    ScopesHere::write_into(&test.path.join("bin"));
    let path = format!("{}:{}", test.path.join("bin").display(), environment["PATH"]);
    environment.insert("PATH".to_string(), path);
    let meminfo = test.path.join("meminfo");
    let machine = |available_mib: i64| format!("MemTotal: {} kB\nMemAvailable: {} kB\n", 65_536 * 1024, available_mib * 1024);
    std::fs::write(&meminfo, machine(30_720)).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
    let parts = ProcessParts {
        clock: Arc::clone(&clock),
        scope: Arc::new(MemoryScope::new(Arc::new(ScopesHere), true)),
        patterns: Arc::new(LogPatterns::new().unwrap()),
        meminfo: meminfo.clone(),
        processes: HostProcesses::new(PathBuf::from("/no/such/proc"), Arc::new(SystemCommands)),
        home: String::new(),
    };
    let table = Arc::new(CellTable::new(parts, Arc::new(SplitGguf::new().unwrap()), clock));
    std::fs::write(test.path.join("scout-config.json"), json!({"controllerUrl": ""}).to_string()).unwrap();
    let config = Arc::new(ScoutConfig::load(&test.path.join("scout-config.json")).unwrap());
    let ram = Some(Arc::new(EngineRam { table }));
    let engines = test.path.join("engines");
    let http = Arc::new(HttpClient::new());
    let installs = EngineInstalls::new(
        &engines,
        Arc::new(SystemCommands),
        http,
        HandClock::at(1_795_000_000),
        environment.clone(),
        config,
        ram,
    );
    let commit = repository(&test.path.join("repo"), &environment);
    let source = json!({"git": {"url": format!("file://{}", test.path.join("repo").display()), "tag": "v1", "commit": commit}});
    let steps = json!([{"run": "echo \"$CARAVAN_MEMORY_MAX_MIB\" > held.txt"}]);
    installs.install(&plan("sample", source.clone(), steps.clone()), None).unwrap();
    let status = ended(&installs);
    assert_eq!(status.get("rc"), Some(&json!(0)), "{status}");
    let folder = engines.join("sample/v1");
    assert_eq!(std::fs::read_to_string(folder.join("held.txt")).unwrap(), "28672\n", "30 GiB free, 2 GiB kept: the ceiling told");
    let asked = std::fs::read_to_string(test.path.join("systemd-run.args")).unwrap();
    assert!(asked.contains("MemoryMax=28672M") && asked.contains("MemoryHigh=25804M"), "the step in its scope: {asked}");
    let lines = status.get("lines").and_then(Value::as_array).cloned().unwrap();
    let said = "# memory: an engine that promises no memory has 28.0 GiB free on this machine beside what runs there and the cells still loading, 2.0 GiB kept free: its scope is held to it, not to a share of the whole machine (issue #316)";
    assert!(lines.contains(&json!(said)), "{lines:?}");
    installs.uninstall("sample", "v1", &[], None).unwrap();
    // The machine is taken in the minute before the next install: 2 500 MiB available, 452 beside what it keeps free.
    std::fs::write(&meminfo, machine(2_500)).unwrap();
    installs.install(&plan("sample", source, steps), None).unwrap();
    let refused = ended(&installs);
    assert_eq!(
        refused.get("error").and_then(Value::as_str),
        Some(
            "install step 1 of 1: the machine's memory has no room for this install step: an engine that promises no memory has 0.4 GiB free on this machine beside what runs there and the cells still loading, 2.0 GiB kept free, less than the 1.0 GiB such an engine is given at least — this start is refused (issue #316)"
        ),
        "{refused}"
    );
    assert!(!folder.join("held.txt").exists(), "negative: the refused step never ran");
}
