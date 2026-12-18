//! A look as the controller asks a stand-in scout: what is refused before the machine is asked, what goes to it, what the answer becomes;
//! and what an engine's package says for the page.
#[cfg(test)]
mod cases {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a test stops where it found something wrong")]

    use super::super::*;
    use crate::domain::engine_icon::IconGiven;
    use crate::store::topology::Topology;
    use crate::tests::{StandIn, TestApp, TestFolder};
    use std::sync::Arc;

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
    const URL: &str = "https://example.org/forge/fast-engine";

    /// A controller with the machine `box`, its scout at `agent_url` and of `version`.
    fn with_machine(name: &str, agent_url: &str, version: &str) -> (TestFolder, Arc<App>) {
        let folder = TestFolder::new(name);
        let app = TestApp::over(&folder.path, &[]);
        let host = json!({"id": "box", "agentUrl": agent_url, "scoutVersion": version});
        app.admin.change(|doc| {
            Topology::of(doc).hosts().insert("box".to_string(), host);
        });
        (folder, app)
    }

    fn look() -> Value {
        json!({"ok": true, "url": URL, "tag": "v2", "commit": COMMIT, "tags": [{"tag": "v2", "commit": COMMIT}], "moreTags": 0,
               "files": ["Cargo.toml", "LICENSE"], "package": null,
               "license": {"file": "LICENSE", "text": "Permission is hereby granted, free of charge, to any person", "whole": true},
               "readme": null})
    }

    fn scout(status: &str, answer: &Value) -> StandIn {
        StandIn::table(vec![(
            "/api/engines/inspect".to_string(),
            status.to_string(),
            String::new(),
            answer.to_string().into_bytes(),
        )])
    }

    #[test]
    fn a_look_goes_to_the_machine_s_scout_and_comes_back_drafted() {
        let scout = scout("200 OK", &look());
        let (_folder, app) = with_machine("looks-drafted", scout.address(), "2.58.0");
        let answer = EngineLooks::of(&app).inspect(&json!({"hostId": "box", "url": URL})).unwrap();
        assert_eq!((answer["found"].clone(), answer["engine"].clone()), (json!("draft"), json!("fast-engine")));
        assert_eq!(answer["check"]["license"], json!("MIT"), "the licence file read by its words");
        assert!(answer["toml"].as_str().unwrap().contains("run = \"cargo build --release\""), "{}", answer["toml"]);
        let asked = scout.asked();
        assert!(asked[0].starts_with("POST /api/engines/inspect "), "{}", asked[0]);
        let body = format!("{{\"url\": \"{URL}\"}}");
        assert!(
            asked[0].contains(&format!("Content-Length: {}\r\n", body.len())),
            "the url alone, no tag: the newest: {}",
            asked[0]
        );
    }

    #[test]
    fn package_file_receipts_hold_the_bytes_to_the_pin_the_scout_read() {
        let mut said = look();
        let manifest = "format = 1\n[engine]\nid = \"fast-engine\"\nicon = \"logo.svg\"\n[words.name]\nen = \"Fast engine\"\n[license]\nspdx = \"MIT\"\n[[install]]\nrun = \"cmake -B build\"\n";
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><rect width="12" height="12"/></svg>"#;
        said["package"] = json!({"file":"caravan-engine.toml","text":manifest,"whole":true});
        said["iconFile"] = json!({"name":"logo.svg","data":net::Base64Std::encode(svg)});
        let scout = scout("200 OK", &said);
        let (_folder, app) = with_machine("looks-icon", scout.address(), "2.60.0");
        let looks = EngineLooks::of(&app);
        let inspected = looks.inspect(&json!({"hostId":"box","url":URL})).unwrap();
        assert!(inspected["check"]["iconImage"].as_str().unwrap().starts_with("data:image/png;base64,"));
        let mut draft = json!({"toml":inspected["toml"],"link":{"url":URL,"tag":"v2","commit":COMMIT},
                               "packageIconFile":inspected["packageIconFile"],"license":{"spdx":"MIT","version":"v2"}});
        assert_eq!(looks.check(&draft).unwrap()["check"]["ok"], true);
        app.admin.saving(|doc| EngineAdds::add(doc, &app.runners, &draft, "owner", 1, IconGiven::Kept)).unwrap();
        assert_eq!(looks.package("fast-engine").unwrap()["check"]["iconImage"], inspected["check"]["iconImage"]);
        draft["link"]["tag"] = json!("v3");
        assert_eq!(looks.check(&draft).unwrap_err().status, 400);
        draft["link"]["tag"] = json!("v2");
        draft["packageIconFile"]["data"] = json!("ZXZpbA==");
        assert_eq!(looks.check(&draft).unwrap_err().status, 400);
    }

    #[test]
    fn a_look_is_refused_before_the_machine_is_asked() {
        let scout = scout("200 OK", &look());
        let (_folder, app) = with_machine("looks-refused", scout.address(), "2.57.0");
        let looks = EngineLooks::of(&app);
        let refused = |body: Value| looks.inspect(&body).unwrap_err();
        assert_eq!(
            refused(json!({"hostId": "box", "url": "git@example.org:forge/x.git"})).status,
            400,
            "an address over TLS or ssh"
        );
        assert_eq!(refused(json!({"hostId": "box", "url": "--upload-pack=x"})).status, 400);
        let old = refused(json!({"hostId": "box", "url": URL}));
        assert_eq!(
            (old.status, old.message.as_str()),
            (409, "box: its scout 2.57.0 does not look at repositories — update the scout to 2.58.0")
        );
        assert_eq!(refused(json!({"hostId": "ghost", "url": URL})).status, 404, "a machine that never reported");
        let strata = "https://github.com/Niko1221/Strata";
        let unknown = refused(json!({"hostId": "box", "url": strata, "engine": "nope"}));
        assert_eq!(
            (unknown.status, unknown.message.as_str()),
            (404, "no engine \"nope\" in the catalog"),
            "an engine chosen that is none"
        );
        assert_eq!(refused(json!({"hostId": "box", "url": strata, "engine": "basalt"})).status, 409, "nor one made elsewhere");
        assert!(scout.asked().is_empty(), "nothing went to the machine");
    }

    /// Of the engines one repository is, the one the person chose is read, at the tag its package pins.
    #[test]
    fn the_engine_chosen_is_the_one_read_at_its_own_pin() {
        let strata = "https://github.com/Niko1221/Strata";
        let scout = scout(
            "200 OK",
            &json!({"ok": true, "url": strata, "tag": "v1", "commit": COMMIT, "tags": [], "moreTags": 0, "files": []}),
        );
        let (_folder, app) = with_machine("looks-chosen", scout.address(), "2.58.0");
        let answer = EngineLooks::of(&app).inspect(&json!({"hostId": "box", "url": strata, "engine": "strata-ds"})).unwrap();
        assert_eq!((answer["found"].clone(), answer["engine"].clone()), (json!("catalog"), json!("strata-ds")));
        let Some(rules::EngineSource::Git { tag, .. }) = app.runners.plan("strata-ds").map(|plan| &plan.source) else {
            panic!("Strata · DeepSeek installs from its repository")
        };
        let body = format!("{{\"url\": \"{strata}\", \"tag\": \"{tag}\"}}");
        assert!(
            scout.asked()[0].contains(&format!("Content-Length: {}\r\n", body.len())),
            "the chosen one's pin: {}",
            scout.asked()[0]
        );
    }

    #[test]
    fn the_machine_s_refusal_keeps_its_status_and_words() {
        let scout = scout("409 Conflict", &json!({"error": "git could not list its tags: fatal: repository not found"}));
        let (_folder, app) = with_machine("looks-machine-refused", scout.address(), "2.58.0");
        let refused = EngineLooks::of(&app).inspect(&json!({"hostId": "box", "url": URL})).unwrap_err();
        assert_eq!(refused.status, 409);
        assert_eq!(refused.message, "box: git could not list its tags: fatal: repository not found");
    }

    #[test]
    fn what_a_package_says_is_read_for_the_page_and_an_engine_of_the_program_is_none() {
        let folder = TestFolder::new("looks-package");
        let app = TestApp::over(&folder.path, &[]);
        let looks = EngineLooks::of(&app);
        let moonshine = looks.package("moonshine").unwrap();
        assert_eq!((moonshine["from"].clone(), moonshine["check"]["license"].clone()), (json!("catalog"), json!("MIT")));
        assert_eq!(moonshine["check"]["version"], json!("0.1.6"));
        assert!(moonshine["toml"].as_str().unwrap().contains("moonshine-voice==0.1.6"));
        let commands: Vec<&str> = moonshine["check"]["commands"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(commands[0], "$ python3 -m venv venv", "what the scout will run, said before it runs");
        assert_eq!(looks.package("custom").unwrap_err().status, 404, "an engine of the program is no package");
        assert!(looks.package("llama-server").is_ok(), "llama.cpp is a package of the catalog (#229)");
        assert_eq!(looks.package("no-such").unwrap_err().status, 404);
        assert_eq!(looks.package("").unwrap_err().status, 400);
    }

    #[test]
    fn a_machine_says_what_its_scout_can_do_for_an_engine() {
        let folder = TestFolder::new("looks-machines");
        let app = TestApp::over(&folder.path, &[]);
        app.admin.change(|doc| {
            let mut topology = Topology::of(doc);
            let hosts = topology.hosts();
            hosts.insert("new".into(), json!({"id": "new", "scoutVersion": "2.58.0", "scoutPlatform": "linux-x86_64"}));
            hosts.insert("copier".into(), json!({"id": "copier", "scoutVersion": "2.60.0", "scoutPlatform": "linux-x86_64"}));
            hosts.insert(
                "mac-copier".into(),
                json!({"id": "mac-copier", "scoutVersion": "2.60.0", "scoutPlatform": "darwin-arm64"}),
            );
            hosts.insert("old".into(), json!({"id": "old", "scoutVersion": "2.57.0"}));
            hosts.insert("mac".into(), json!({"id": "mac", "scoutVersion": "2.58.0", "scoutPlatform": "darwin-arm64"}));
            hosts.insert("mute".into(), json!({"id": "mute"}));
        });
        let answer = EngineInstalls::of(&app).installed().unwrap();
        assert_eq!(
            answer["needs"],
            json!({"installs": "2.56.0", "looks": "2.58.0", "copies": "2.60.0", "trials": "2.65.0"}),
            "the versions each takes, said for the page"
        );
        let machines = answer["machines"].clone();
        let by = |id: &str| machines.as_array().unwrap().iter().find(|machine| machine["hostId"] == id).cloned().unwrap();
        let can = |id: &str| (by(id)["installs"].clone(), by(id)["looks"].clone(), by(id)["cells"].clone());
        assert_eq!(can("new"), (json!(true), json!(true), json!(true)));
        assert_eq!(can("old"), (json!(true), json!(false), json!(true)), "a scout of before the look installs and does not look");
        assert_eq!(can("mac"), (json!(false), json!(true), json!(false)), "a scout that only reports installs nothing");
        assert_eq!(
            can("mute"),
            (json!(false), json!(false), json!(true)),
            "a scout that says no version is not known to do either"
        );
        let copies = |id: &str| by(id)["copies"].clone();
        assert_eq!(
            (copies("copier"), copies("new")),
            (json!(true), json!(false)),
            "#225: a scout of 2.60.0 makes a copy's pieces"
        );
        assert_eq!(
            (copies("mac-copier"), copies("mute")),
            (json!(false), json!(false)),
            "negative: a Mac's reports alone; unsaid is no"
        );
    }
}
