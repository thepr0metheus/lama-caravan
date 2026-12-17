//! The servers of a machine on real folders: the build of before, the versions of the package, what a start runs and what refuses.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

use super::*;
use crate::runtimes::installs::EngineShelf;
use crate::tests::TestFolder;
use serde_json::json;
use std::fs;

/// A home with a build of before at `~/llama.cpp` when `before`, and the servers of it.
fn home(name: &str, before: bool) -> (TestFolder, LlamaServers) {
    let test = TestFolder::new(name);
    let home = test.path.clone();
    let server = home.join("llama.cpp/build/bin/llama-server");
    if before {
        fs::create_dir_all(server.parent().unwrap()).unwrap();
        fs::write(&server, "#!/bin/sh\n").unwrap();
    }
    let file = home.join("config.json");
    fs::write(&file, json!({"llamaServerBin": server.display().to_string()}).to_string()).unwrap();
    let servers = LlamaServers::new(Arc::new(ScoutConfig::load(&file).unwrap()), &home);
    (test, servers)
}

/// A version of the package in the home: its folder with a mark of `state`, and its server when `built`.
fn version(home: &Path, name: &str, state: &str, finished: i64, built: bool) -> PathBuf {
    let folder = home.join("engines/llama-server").join(name);
    fs::create_dir_all(&folder).unwrap();
    EngineShelf::write_mark(&folder, &json!({"engine": "llama-server", "version": name, "state": state, "finishedAt": finished}))
        .unwrap();
    if built {
        let server = folder.join("build/bin/llama-server");
        fs::create_dir_all(server.parent().unwrap()).unwrap();
        fs::write(server, "#!/bin/sh\n").unwrap();
    }
    folder
}

#[test]
fn a_start_runs_the_named_version_else_the_build_of_before() {
    let (test, servers) = home("llama-servers-start", true);
    let before = test.path.join("llama.cpp/build/bin/llama-server");
    assert_eq!(servers.for_start(None).unwrap(), before, "no version named: the build of before, as before the package");
    assert_eq!(servers.for_start(Some("  ")).unwrap(), before, "a name of nothing names nothing");
    let pin = version(&test.path, "v1.1.0", "installed", 10, true);
    assert_eq!(servers.for_start(Some(&pin.display().to_string())).unwrap(), pin.join("build/bin/llama-server"));
    assert_eq!(servers.for_start(None).unwrap(), before, "negative: a version not named is not taken in its place");
}

#[test]
fn a_named_version_that_is_not_whole_here_is_refused_and_never_traded_for_the_build_of_before() {
    let (test, servers) = home("llama-servers-refused", true);
    let refused = |named: &Path| servers.for_start(Some(&named.display().to_string())).unwrap_err().message;
    let failed = version(&test.path, "b12854", "failed", 5, true);
    assert!(refused(&failed).contains("is not installed whole"), "{}", refused(&failed));
    let unbuilt = version(&test.path, "b12800", "installed", 6, false);
    assert!(refused(&unbuilt).contains("its build does not"), "{}", refused(&unbuilt));
    let outside = test.path.join("elsewhere/v1.1.0");
    fs::create_dir_all(&outside).unwrap();
    assert!(refused(&outside).contains("is no version folder"), "{}", refused(&outside));
    let missing = test.path.join("engines/llama-server/v9");
    assert!(refused(&missing).contains("is not installed whole"), "{}", refused(&missing));
}

#[test]
fn with_no_build_of_before_a_start_that_names_no_version_says_what_the_machine_holds() {
    let (test, servers) = home("llama-servers-none", false);
    let before = test.path.join("llama.cpp/build/bin/llama-server");
    assert_eq!(servers.for_start(None).unwrap(), before, "no version here: the process start refuses a build that is not there");
    version(&test.path, "v1.1.0", "installed", 10, true);
    let refused = servers.for_start(None).unwrap_err().message;
    assert!(refused.contains("is not there") && refused.contains("it holds v1.1.0 of its package"), "{refused}");
    assert!(refused.contains("choose one on /engines"), "{refused}");
    let file = test.path.join("empty.json");
    fs::write(&file, json!({"llamaServerBin": ""}).to_string()).unwrap();
    let unset = LlamaServers::new(Arc::new(ScoutConfig::load(&file).unwrap()), &test.path.join("nobody"));
    let refused = unset.for_start(None).unwrap_err().message;
    assert!(refused.contains("no build of before is set") && refused.contains("install llama.cpp's package"), "{refused}");
}

#[test]
fn the_package_holds_the_machine_once_a_version_stands_whole() {
    let (test, servers) = home("llama-servers-packaged", true);
    assert!(servers.packaged().is_none() && servers.refusal().is_none(), "no version: the build of before is the machine's");
    version(&test.path, "b12854", "failed", 30, true);
    version(&test.path, "b12900", "installing", 40, false);
    assert!(servers.refusal().is_none(), "negative: a failed install and one under way hold nothing");
    version(&test.path, "v1.1.0", "installed", 10, true);
    version(&test.path, "b12800", "installed", 20, true);
    fs::create_dir_all(test.path.join("engines/llama-server/.caravan-copy")).unwrap();
    let names: Vec<String> = servers.whole().into_iter().map(|one| one.version).collect();
    assert_eq!(names, ["b12800", "v1.1.0"], "the versions whole, a hidden folder none of them");
    assert_eq!(servers.packaged().unwrap().version, "b12800", "the version installed last");
    let refused = servers.refusal().unwrap();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("(b12800, v1.1.0)") && refused.message.contains("/engines"), "{}", refused.message);
}

#[test]
fn a_process_runs_a_server_here_by_the_build_of_before_or_a_version_s_folder() {
    let (test, servers) = home("llama-servers-runs", true);
    let before = test.path.join("llama.cpp/build/bin/llama-server").display().to_string();
    let versioned = test.path.join("engines/llama-server/v1.1.0/build/bin/llama-server").display().to_string();
    assert!(servers.runs(&format!("{before} --port 22001")));
    assert!(servers.runs(&format!("{versioned} --port 22002")));
    assert!(!servers.runs("/usr/bin/python3 -m vllm serve"), "negative: another engine");
    assert!(
        !servers.runs(&test.path.join("engines/llama-server-old/x").display().to_string()),
        "negative: another folder of a like name"
    );
    assert_eq!(servers.patterns().len(), 2);
}
