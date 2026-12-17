#![allow(clippy::unwrap_used, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::*;

fn git_plan() -> Value {
    json!({
        "engine": "sample",
        "source": {"git": {"url": "https://example.org/sample.git", "tag": "v1.2.3", "commit": "0123456789abcdef0123456789abcdef01234567"}},
        "install": [{"run": "python3 -m venv venv", "say": "its own Python"}, {"run": "venv/bin/pip install sample==1.2.3"}],
        "needs": {"tools": ["python3", "cmake"], "cuda": "12.4", "python": "3.10", "notes": "a compiler"}
    })
}

fn git_plan_with_commit(commit: &str) -> Value {
    let mut plan = git_plan();
    plan["source"]["git"]["commit"] = json!(commit);
    plan
}

fn refusal(plan: &Value) -> String {
    EnginePlan::read(plan).err().unwrap_or_else(|| panic!("read: {plan}")).to_string()
}

#[test]
fn a_plan_reads_and_writes_back_the_same() {
    let plan = EnginePlan::read(&git_plan()).unwrap();
    assert_eq!(plan.engine, "sample");
    assert_eq!((plan.version(), plan.tag().as_str(), plan.source.kind()), ("v1.2.3", "sample@v1.2.3", "git"));
    assert_eq!(plan.install.len(), 2);
    assert_eq!(plan.install.first().unwrap().say.as_deref(), Some("its own Python"));
    assert_eq!(plan.install.get(1).unwrap().say, None, "a step that says nothing is not given words");
    assert_eq!(plan.needs.tools, ["python3", "cmake"]);
    assert_eq!(plan.needs.cuda.as_ref().map(Release::text), Some("12.4"));
    assert_eq!(plan.json(), git_plan(), "what the controller sends is what the scout reads");
    assert_eq!(EnginePlan::read(&plan.json()).unwrap(), plan);
}

#[test]
fn each_source_names_its_version() {
    let archive = json!({"engine": "e", "source": {"archive": {"url": "https://x/e.tar.gz", "sha256": "a".repeat(64), "version": "b10743"}}});
    let plan = EnginePlan::read(&archive).unwrap();
    assert_eq!((plan.version(), plan.source.kind()), ("b10743", "archive"));
    assert_eq!(plan.install, Vec::new(), "no steps is none");
    assert_eq!(plan.needs, EngineNeeds::default(), "no needs is none");
    let pip = json!({"engine": "e", "source": {"pip": {"packages": ["faster-whisper==1.1.0", "ctranslate2==4.5.0"]}}});
    assert_eq!(EnginePlan::read(&pip).unwrap().version(), "1.1.0", "the first package is the engine");
    assert_eq!(EnginePlan::read(&EnginePlan::read(&pip).unwrap().json()).unwrap().version(), "1.1.0");
}

#[test]
fn what_does_not_read_is_refused_by_its_place() {
    let mut plan = git_plan();
    plan["source"]["git"]["commit"] = json!("v1.2.3");
    assert!(refusal(&plan).starts_with("source.git.commit: not of its form"), "{}", refusal(&plan));
    let mut plan = git_plan();
    plan["source"]["git"]["tag"] = json!("release/1.0");
    let folder = EnginePlan::read(&plan).err().unwrap();
    assert_eq!(
        (folder.at.as_str(), folder.folder),
        ("source.git.tag", true),
        "a tag with a slash would leave its folder: {folder}"
    );
    let pip = json!({"engine": "e", "source": {"pip": {"packages": ["e==1!2.0"]}}});
    let folder = EnginePlan::read(&pip).err().unwrap();
    assert_eq!((folder.at.as_str(), folder.folder), ("source.pip.packages[1]", true), "{folder}");
    let archive =
        json!({"engine": "e", "source": {"archive": {"url": "https://x", "sha256": "a".repeat(64), "version": ".hidden"}}});
    assert_eq!(EnginePlan::read(&archive).err().map(|refused| refused.at), Some("source.archive.version".to_string()));
    assert!(!EnginePlan::read(&git_plan_with_commit("v1")).err().unwrap().folder, "only the version's refusal is the folder's");
    let mut plan = git_plan();
    plan["source"]["git"]["url"] = json!("--upload-pack=touch /tmp/x");
    assert!(refusal(&plan).starts_with("source.git.url"), "an address that is an option of git: {}", refusal(&plan));
    for (url, why) in [("--upload-pack=touch", "an option of git"), ("https://example.org/a b.git", "two words")] {
        let mut plan = git_plan();
        plan["source"]["git"]["url"] = json!(url);
        assert!(refusal(&plan).starts_with("source.git.url: not of its form"), "{why}: {}", refusal(&plan));
    }
    for tools in [json!([""]), json!(["c make"]), json!([5]), json!("cmake")] {
        let mut plan = git_plan();
        plan["needs"]["tools"] = tools.clone();
        assert_eq!(refusal(&plan), "needs.tools: a list of words", "{tools}");
    }
    let mut plan = git_plan();
    plan["source"]["pip"] = json!({"packages": ["e==1"]});
    assert!(refusal(&plan).starts_with("source: one of git, archive, pip, not 2"), "{}", refusal(&plan));
    let mut plan = git_plan();
    plan["source"] = json!({"image": {"ref": "x"}});
    assert_eq!(refusal(&plan), "source.image: a field the plan does not know", "a kind the scout does not know");
    let mut plan = git_plan();
    plan["source"] = json!({});
    assert!(refusal(&plan).starts_with("source: one of git, archive, pip, not 0"));
    let mut plan = git_plan();
    plan["engine"] = json!("../etc");
    assert!(refusal(&plan).starts_with("engine:"), "{}", refusal(&plan));
    let mut plan = git_plan();
    plan["force"] = json!(true);
    assert_eq!(refusal(&plan), "force: a field the plan does not know");
    let mut plan = git_plan();
    plan["install"][1]["run"] = json!("sudo make install");
    assert_eq!(refusal(&plan), "install[2].run: root: the system part is the owner's, in [needs]");
    let mut plan = git_plan();
    plan["install"][0]["run"] = json!("make\nrm -rf ~");
    assert_eq!(refusal(&plan), "install[1].run: one line of words");
    let mut plan = git_plan();
    plan["needs"]["cuda"] = json!("12.x");
    assert_eq!(refusal(&plan), "needs.cuda: not a release: 12.x");
    let mut plan = git_plan();
    plan["needs"]["tools"] = json!(["cmake", "cmake"]);
    assert_eq!(refusal(&plan), "needs.tools: cmake twice");
    let pip = json!({"engine": "e", "source": {"pip": {"packages": ["e>=1"]}}});
    assert!(refusal(&pip).starts_with("source.pip.packages: not a pin"), "{}", refusal(&pip));
    let pip = json!({"engine": "e", "source": {"pip": {"packages": []}}});
    assert_eq!(refusal(&pip), "source.pip.packages: empty");
    let archive = json!({"engine": "e", "source": {"archive": {"url": "https://x", "sha256": "abc", "version": "1"}}});
    assert!(refusal(&archive).starts_with("source.archive.sha256: not of its form"));
    assert_eq!(refusal(&json!([])), "plan: an object");
    assert_eq!(refusal(&json!({"engine": "e"})), "source: required");
}

#[test]
fn a_folder_word_is_one_folder_and_nothing_past_it() {
    for good in ["v1.2.3", "b4567", "1.0.0+cu124", "ik-llama", "A_1"] {
        assert!(EngineFolder::holds(good), "{good}");
    }
    for bad in ["", "..", ".hidden", "-rf", "a/b", "a b", "a\\b", "$(x)", "é", &"a".repeat(81)] {
        assert!(!EngineFolder::holds(bad), "{bad}");
    }
    assert!(EngineFolder::holds(&"a".repeat(80)));
}

#[test]
fn a_release_is_compared_number_by_number() {
    let release = |text: &str| Release::read(text).unwrap();
    assert!(release("12.4").at_least(&release("12.4")));
    assert!(release("12.10").at_least(&release("12.9")), "numbers, not letters");
    assert!(!release("12.2").at_least(&release("12.4")));
    assert!(release("13").at_least(&release("12.9.9")));
    assert!(!release("3.9").at_least(&release("3.10")));
    assert!(release("3.10.0").at_least(&release("3.10")), "a number not written is 0");
    for bad in ["", "12.", ".4", "12.4.1.0", "v12", "12.x", "99999999999", "12.+4", "+12", "12.-4"] {
        assert_eq!(Release::read(bad), None, "{bad}");
    }
    assert_eq!(Release::first_in("Python 3.12.3").map(|found| found.text().to_string()).as_deref(), Some("3.12.3"));
    assert_eq!(Release::first_in("Python 3.13.0rc1\n").map(|found| found.text().to_string()).as_deref(), Some("3.13.0"));
    assert_eq!(Release::first_in("Python, no version"), None);
}

#[test]
fn the_pins_have_their_forms() {
    assert!(PinForms::commit(&"0".repeat(40)) && !PinForms::commit(&"0".repeat(39)) && !PinForms::commit(&"A".repeat(40)));
    assert!(PinForms::sha256(&"f".repeat(64)) && !PinForms::sha256(&"g".repeat(64)));
    assert!(PinForms::pin("faster-whisper==1.1.0") && PinForms::pin("vllm[audio]==0.11.0"));
    assert!(
        !PinForms::pin("faster-whisper>=1.1.0") && !PinForms::pin("==1") && !PinForms::pin("e==") && !PinForms::pin("e[]==1")
    );
    assert_eq!(PinForms::pinned("vllm[audio]==0.11.0"), Some("0.11.0"));
    assert_eq!(PinForms::pinned("vllm"), None);
    assert!(PinForms::asks_root("sudo apt-get install cmake") && PinForms::asks_root("make && doas make install"));
    assert!(PinForms::asks_root("(sudo true)") && PinForms::asks_root("x;sudo y"));
    assert!(!PinForms::asks_root("pseudo-make") && !PinForms::asks_root("echo sudoers"));
}

/// The files beside a source (#225): read and written back the same, in their order, and said before the steps; a plan that names none
/// writes no `fetch`, as a plan of before.
#[test]
fn the_files_beside_a_source_read_back_in_order_and_are_said_before_the_steps() {
    let sum = "4".repeat(64);
    let mut said = git_plan();
    said["fetch"] = json!([
        {"url": "https://example.org/kernels.tar.gz", "sha256": sum, "name": "kernels.tar.gz", "say": "the kernels"},
        {"url": "https://example.org/table.bin", "sha256": "5".repeat(64), "name": "table.bin"}
    ]);
    let plan = EnginePlan::read(&said).unwrap();
    let names: Vec<&str> = plan.fetch.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["kernels.tar.gz", "table.bin"]);
    assert_eq!((plan.fetch[0].say.as_deref(), plan.fetch[1].say.as_deref()), (Some("the kernels"), None));
    assert_eq!(plan.json(), said, "what the controller sends is what the scout reads");
    assert_eq!(EnginePlan::read(&plan.json()).unwrap(), plan);
    let lines = plan.said();
    let line = format!(
        "# fetch https://example.org/kernels.tar.gz as {{home}}/kernels.tar.gz; it is kept only when its SHA-256 is {sum}"
    );
    let first = lines.iter().position(|said| *said == line);
    let step = lines.iter().position(|said| said == "$ sh -c python3 -m venv venv");
    assert!(first.is_some_and(|first| step.is_some_and(|step| first < step)), "fetched before the first step: {lines:?}");
    let none = EnginePlan::read(&git_plan()).unwrap();
    assert!(none.fetch.is_empty() && none.json().get("fetch").is_none(), "negative: no file is no field at all");
}

#[test]
fn a_file_beside_a_source_is_refused_by_its_place() {
    let file = |name: &str, sha256: &str, url: &str| json!({"url": url, "sha256": sha256, "name": name});
    let with = |files: Value| {
        let mut plan = git_plan();
        plan["fetch"] = files;
        refusal(&plan)
    };
    let sum = "a".repeat(64);
    let good = "https://example.org/a.bin";
    assert_eq!(
        with(json!([file("a.bin", &sum, good), file("a.bin", &"b".repeat(64), good)])),
        "fetch[2].name: a.bin twice: one name is one file"
    );
    for name in [".hidden", "sub/a.bin", "../a.bin", "a b"] {
        assert!(with(json!([file(name, &sum, good)])).starts_with("fetch[1].name: not of its form"), "{name}");
    }
    assert!(with(json!([file("a.bin", "abc", good)])).starts_with("fetch[1].sha256: not of its form"));
    assert!(with(json!([file("a.bin", &sum, "--output=/etc/x")])).starts_with("fetch[1].url: not of its form"));
    assert_eq!(with(json!([{"url": good, "name": "a.bin"}])), "fetch[1].sha256: required");
    assert_eq!(
        with(json!([{"url": good, "sha256": sum, "name": "a.bin", "mode": "x"}])),
        "fetch[1].mode: a field the plan does not know"
    );
    assert_eq!(with(json!({"url": good})), "fetch: a list of files");
}
