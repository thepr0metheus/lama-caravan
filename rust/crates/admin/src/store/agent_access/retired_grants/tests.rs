#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "test fixture checks fail at the mismatched record")]
use crate::store::agent_access::{AgentAccess, AuditQuery};
use crate::tests::TestFolder;
use rules::PythonJson;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[test]
fn retiring_binding_grants_preserves_tokens_and_does_not_promote_writers() {
    let folder = TestFolder::new("agent-retired-grants");
    let path = folder.path.join("agent-access.json");
    let access = AgentAccess::open(path.clone());
    let account = access.create("operator", "Binding writer", 1_000).unwrap();
    let id = account["account"]["id"].as_str().unwrap();
    let issued = access.issue("operator", id, 1, 9_000, 1_000).unwrap();
    let token = issued["token"].as_str().unwrap();
    drop(access);

    let mut old: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let read = json!({"action": "params.read", "target": {"groupId": "tabChat"}});
    old["accounts"][0]["grants"] = json!([read,
        {"action": "bindings.write", "target": {"groupId": "tabChat", "hostId": "box", "engineId": "llama-server"}}]);
    let old = old.to_string();
    std::fs::write(&path, &old).unwrap();

    let access = AgentAccess::open(path.clone());
    let identity = access.identify(&format!("Bearer {token}"), 1_001).unwrap().unwrap();
    assert_eq!(identity.grants, [read]);
    assert_eq!(std::fs::read_to_string(path.with_extension("json.bak-before-alias-grants")).unwrap(), old);
    assert!(!std::fs::read_to_string(path).unwrap().contains("bindings.write"));
}

/// An agent's account as #715 finds it: 20 grants, 2 of them `engines.install` (one machine, two engines) among 18 of actions that stay,
/// a token, and a journal that names the retired action twice — the grants an administrator set and an install the agent made.
struct InstallGrants {
    _folder: TestFolder,
    path: PathBuf,
    token: String,
    id: String,
    /// The document as 2.2.25 wrote it: `PythonJson::indented_letters`, the one format `AgentDocument::text` writes.
    old: String,
}

impl InstallGrants {
    const ENGINES: [&'static str; 2] = ["moonshine", "voice-clone"];
    const COPY: &'static str = "json.bak-before-engine-install-grants";

    fn install(engine: &str) -> Value {
        json!({"action": "engines.install", "target": {"hostId": "gpu-box", "engineId": engine}})
    }

    /// The 18 grants that stay, in their order.
    fn kept() -> Vec<Value> {
        let mut grants: Vec<Value> = (1..=6)
            .flat_map(|n| {
                let group = format!("tab{n}");
                [
                    json!({"action": "params.read", "target": {"groupId": group}}),
                    json!({"action": "aliases.write", "target": {"groupId": group}}),
                ]
            })
            .collect();
        grants.extend([
            json!({"action": "catalog.read", "target": {"hostId": "gpu-box"}}),
            json!({"action": "sets.write", "target": {"engineId": "llama-server"}}),
            json!({"action": "weightEndings.write", "target": {}}),
            json!({"action": "engine_ids.write", "target": {}}),
            json!({"action": "model_fits.write", "target": {}}),
            json!({"action": "assemblies.stop", "target": {"hostId": "gpu-box", "cellId": "c8080"}}),
        ]);
        grants
    }

    /// All 20, the two installs among the rest.
    fn granted() -> Vec<Value> {
        let mut grants = Self::kept();
        grants.insert(2, Self::install(Self::ENGINES[0]));
        grants.insert(11, Self::install(Self::ENGINES[1]));
        grants
    }

    fn new(name: &str) -> Self {
        let folder = TestFolder::new(name);
        let path = folder.path.join("agent-access.json");
        let access = AgentAccess::open(path.clone());
        let account = access.create("operator", "Engine installer", 1_000).unwrap();
        let id = account["account"]["id"].as_str().unwrap().to_string();
        let token = access.issue("operator", &id, 1, 9_000, 1_000).unwrap()["token"].as_str().unwrap().to_string();
        drop(access);
        let mut doc: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        doc["accounts"][0]["grants"] = json!(Self::granted());
        let journal = doc["audit"].as_array_mut().unwrap();
        journal.push(json!({"actor": "operator", "actorKind": "admin", "action": "set-grants", "agentId": id, "at": 1_001,
                            "result": "ok", "operationId": "grants-1", "target": {"before": [], "after": Self::granted()}}));
        journal.push(json!({"actor": id, "actorKind": "agent", "action": "engines.install", "agentId": id, "at": 1_002, "kind": "operation",
                            "result": "ok", "operationId": "install-1",
                            "target": {"hostId": "gpu-box", "engineId": Self::ENGINES[0], "version": "v1"}}));
        let old = PythonJson::indented_letters(&doc);
        std::fs::write(&path, &old).unwrap();
        Self { _folder: folder, path, token, id, old }
    }

    /// The document as #715 leaves it: the 18 grants that stay, and the journal as it was — history is no grant.
    fn after(&self) -> Value {
        let mut doc: Value = serde_json::from_str(&self.old).unwrap();
        doc["accounts"][0]["grants"] = json!(Self::kept());
        doc
    }

    /// The journal of a document as the controller writes it, cut from the text: from its key, two spaces in (a key inside an account
    /// is deeper), to the closing brace of the document. Nothing is parsed or written again.
    fn journal(text: &str) -> &str {
        let start = text.find("\n  \"audit\": ").unwrap();
        &text[start..text.rfind("\n}").unwrap()]
    }

    fn file(path: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    fn copy(&self, extension: &str) -> PathBuf {
        self.path.with_extension(extension)
    }

    fn grants_of(&self, access: &AgentAccess) -> Vec<Value> {
        access.identify(&format!("Bearer {}", self.token), 1_003).unwrap().unwrap().grants
    }

    fn revision(&self, access: &AgentAccess) -> u64 {
        let accounts = access.accounts(1_003).unwrap();
        accounts.iter().find(|row| row["id"] == self.id.as_str()).unwrap()["revision"].as_u64().unwrap()
    }

    /// Whether any account of the document at `path` holds a grant of the retired action: the grants alone, never the journal.
    fn granted_anywhere(path: &Path) -> bool {
        Self::file(path)["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|row| row["grants"].as_array().cloned().unwrap_or_default())
            .any(|grant| grant["action"] == "engines.install")
    }
}

/// #715: the two install grants leave as the document is read, before the strict reading that would close it. The account keeps its
/// token and its other 18 grants in their order, the journal stays as it was, and the document of before is kept once beside the file.
#[test]
fn retiring_the_install_grants_keeps_the_other_eighteen_the_token_and_the_journal() {
    let stand = InstallGrants::new("agent-retired-install");
    let access = AgentAccess::open(stand.path.clone());
    assert_eq!(stand.grants_of(&access), InstallGrants::kept(), "the agent signs in with the 18 that stay");
    let accounts = access.accounts(1_003).unwrap();
    assert_eq!(accounts[0]["grants"], json!(InstallGrants::kept()), "the panel reads them too");
    assert_eq!(accounts[0]["tokenState"], "active");
    let file = InstallGrants::file(&stand.path);
    assert_eq!(file, stand.after(), "the file is the document after #715, the reader of 2.2.25 reads it (next test)");
    assert_eq!(file["audit"], InstallGrants::file(&stand.copy(InstallGrants::COPY))["audit"], "the journal is as it was");
    assert!(!InstallGrants::granted_anywhere(&stand.path));
    assert_eq!(std::fs::read_to_string(stand.copy(InstallGrants::COPY)).unwrap(), stand.old, "the copy is the bytes of before");
    assert!(!stand.copy("json.bak-before-alias-grants").exists(), "negative: no binding grant was there, so no copy of #648");
    drop(access);

    // Read again: nothing to retire, nothing written — neither the file nor its copy.
    let written = std::fs::read(&stand.path).unwrap();
    let access = AgentAccess::open(stand.path.clone());
    assert_eq!(stand.grants_of(&access), InstallGrants::kept());
    assert_eq!(std::fs::read(&stand.path).unwrap(), written, "a second reading writes nothing");
    assert_eq!(std::fs::read_to_string(stand.copy(InstallGrants::COPY)).unwrap(), stand.old);
    drop(access);

    // A controller of before (after a rollback) grants one again: it leaves again, and the copy stays the first one.
    let mut again = InstallGrants::file(&stand.path);
    again["accounts"][0]["grants"].as_array_mut().unwrap().push(InstallGrants::install("whisper"));
    std::fs::write(&stand.path, again.to_string()).unwrap();
    let access = AgentAccess::open(stand.path.clone());
    assert_eq!(stand.grants_of(&access), InstallGrants::kept());
    assert_eq!(
        std::fs::read_to_string(stand.copy(InstallGrants::COPY)).unwrap(),
        stand.old,
        "an earlier copy is never written over"
    );
}

/// I-1 of the review of step 1 (note 21475): in the format the controller writes, the journal keeps its bytes. Its part of the file
/// after the retirement is the part before, both cut from the text as it lies on disk; the reader of the journal finds both old events
/// as they were, and the one of the install by its engine (#390).
#[test]
fn the_journal_keeps_its_bytes_in_the_format_the_controller_writes() {
    let stand = InstallGrants::new("agent-install-journal-bytes");
    let journal = InstallGrants::journal(&stand.old);
    assert!(journal.contains("\"engines.install\"") && journal.contains("\"set-grants\""), "the cut holds both old events");
    let access = AgentAccess::open(stand.path.clone());
    let file = std::fs::read_to_string(&stand.path).unwrap();
    assert!(!InstallGrants::granted_anywhere(&stand.path), "the grants left, so the file was written again");
    assert_eq!(InstallGrants::journal(&file), journal, "the journal's bytes are those of before");

    let mut events = access.audit(&AuditQuery::default()).unwrap();
    events.reverse();
    let before: Value = serde_json::from_str(&stand.old).unwrap();
    assert_eq!(json!(events), before["audit"], "every event is read as it was, in its order");
    assert_eq!(
        events.iter().rev().take(2).map(|event| event["action"].as_str().unwrap()).collect::<Vec<_>>(),
        ["engines.install", "set-grants"]
    );
    let found = access.audit(&AuditQuery { engine: Some(InstallGrants::ENGINES[0]), ..AuditQuery::default() }).unwrap();
    let install = before["audit"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(found, [install], "the install is found by its engine");
}

/// The file #715 leaves, read by the reader of before: the reading of the accounts document is one in 2.2.24 and 2.2.25, and this test
/// passes on `024f2d541` (2.2.25) as it does here — a rollback reads the 18 grants, the token and the journal, and writes nothing.
#[test]
fn the_document_after_the_retirement_is_read_as_it_is() {
    let stand = InstallGrants::new("agent-after-install-retired");
    let after = stand.after().to_string();
    std::fs::write(&stand.path, &after).unwrap();
    let access = AgentAccess::open(stand.path.clone());
    assert_eq!(stand.grants_of(&access), InstallGrants::kept());
    assert_eq!(access.accounts(1_003).unwrap()[0]["grants"], json!(InstallGrants::kept()));
    assert_eq!(std::fs::read_to_string(&stand.path).unwrap(), after, "read, never written");
    assert!(!stand.copy(InstallGrants::COPY).exists(), "negative: nothing to retire, so no copy");
}

/// The retired action is no grant to give: the whole list is refused, the account's revision stays. The 18 that stay are saved, and a
/// document opened again holds them.
#[test]
fn the_install_grant_is_refused_and_the_rest_is_saved_and_read_again() {
    let stand = InstallGrants::new("agent-install-refused");
    let access = AgentAccess::open(stand.path.clone());
    let revision = stand.revision(&access);
    let refused = access.set_grants("operator", &stand.id, revision, &json!(InstallGrants::granted()), 1_003).unwrap_err();
    assert_eq!((refused.status, refused.message.as_str()), (400, "unknown agent action"));
    assert_eq!(stand.revision(&access), revision, "a refused list changes nothing");
    assert!(!InstallGrants::granted_anywhere(&stand.path));

    let saved = access.set_grants("operator", &stand.id, revision, &json!(InstallGrants::kept()), 1_003).unwrap();
    assert_eq!(saved["account"]["grants"], json!(InstallGrants::kept()));
    drop(access);
    let access = AgentAccess::open(stand.path.clone());
    assert_eq!(stand.grants_of(&access), InstallGrants::kept());
    assert_eq!(stand.revision(&access), revision + 1);
    assert_eq!(std::fs::read_to_string(stand.copy(InstallGrants::COPY)).unwrap(), stand.old, "the copy is not written again");
}

/// Both retired actions in one document: each keeps its own copy, both of the bytes before either left, and the file is written once.
/// The rule of #648 stays: an account left without an alias writing grant is only named, never given one.
#[test]
fn both_retired_actions_keep_a_copy_of_the_bytes_before() {
    let stand = InstallGrants::new("agent-retired-both");
    let mut doc = InstallGrants::file(&stand.path);
    doc["accounts"][0]["grants"].as_array_mut().unwrap().push(
        json!({"action": "bindings.write", "target": {"groupId": "tabChat", "hostId": "gpu-box", "engineId": "llama-server"}}),
    );
    let old = doc.to_string();
    std::fs::write(&stand.path, &old).unwrap();
    let access = AgentAccess::open(stand.path.clone());
    assert_eq!(stand.grants_of(&access), InstallGrants::kept(), "the aliases.write grants stay as they were, no new one");
    for copy in ["json.bak-before-alias-grants", InstallGrants::COPY] {
        assert_eq!(std::fs::read_to_string(stand.copy(copy)).unwrap(), old, "{copy}: the bytes before either action left");
    }
    let file = std::fs::read_to_string(&stand.path).unwrap();
    assert!(!file.contains("bindings.write"));
    assert!(!InstallGrants::granted_anywhere(&stand.path));
}

/// A copy that cannot be written stops the retirement before the file is replaced: the file keeps its bytes, and the document stays
/// closed (503) rather than lose what it was.
#[test]
fn a_copy_not_written_leaves_the_file_as_it_was_and_the_store_closed() {
    let stand = InstallGrants::new("agent-install-copy-refused");
    let blocked = stand.copy(InstallGrants::COPY);
    std::fs::create_dir_all(&blocked).unwrap();
    std::fs::write(blocked.join("in-the-way"), "a folder where the copy goes").unwrap();
    let access = AgentAccess::open(stand.path.clone());
    assert_eq!(access.accounts(1_003).unwrap_err().status, 503);
    assert_eq!(std::fs::read_to_string(&stand.path).unwrap(), stand.old, "the file is not replaced");
}

/// Negative: only the retired actions leave. A grant of an action the controller never had still closes the document, as before.
#[test]
fn another_unknown_action_still_closes_the_store() {
    let stand = InstallGrants::new("agent-unknown-action");
    let mut doc = InstallGrants::file(&stand.path);
    doc["accounts"][0]["grants"] = json!([{"action": "nope.write", "target": {}}]);
    let old = doc.to_string();
    std::fs::write(&stand.path, &old).unwrap();
    let access = AgentAccess::open(stand.path.clone());
    assert_eq!(access.accounts(1_003).unwrap_err().status, 503);
    assert_eq!(std::fs::read_to_string(&stand.path).unwrap(), old);
    assert!(!stand.copy(InstallGrants::COPY).exists());
}
