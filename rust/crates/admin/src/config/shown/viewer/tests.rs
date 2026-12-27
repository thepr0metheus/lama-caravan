//! What a viewer is told of each kind of field, and that the answer itself stays as it was.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "fixed input in a test stand")]

use super::ViewerSight;
use files::Unread;
use serde_json::{Value, json};
use std::path::Path;

/// The sight of an account by a dictionary of two aliases: `u-ctx` takes a number, `u-key` gives its value to `--api-key`.
fn sight() -> ViewerSight {
    let command = |flag: &str| json!({"commands": {"E1": {"words": [flag, "{v}"]}}});
    let placed = json!({"commands": {"E1": {"words": ["--gpu", "{v}"], "places": {"ram": ["--cpu-token", "{v}"]}}}});
    let entries = json!({"u-ctx": command("--ctx"), "u-key": command("--api-key"), "u-env": command("--env=HF_TOKEN={v}"),
                         "u-short": command("-hft"), "u-placed": placed, "u-none": {"commands": {}}, "u-old": {}});
    let doc = json!({"paramEntries": entries});
    ViewerSight::of("/api/topology", doc.as_object().unwrap()).unwrap()
}

#[test]
fn a_build_s_settings_keep_their_names_and_lose_their_secrets() {
    let answer = json!({"nodes": [{"servers": [{"slotConfig": {
        "RUNNER": "custom", "MODEL_FILE": "maker/a.gguf", "CTX_SIZE": "4096", "PORT": 22_004, "API_KEY": "fake", "API_KEY_FILE": "/keys.txt",
        "ENV": "HF_TOKEN=fa,ke\nCUDA_VISIBLE_DEVICES=0,1\nDEVICE = cuda:1,LABEL=x\n# fake\nEMPTY=",
        "COMMAND": "exec bash -c 'run --api-key fake'", "EXTRA_ARGS": "--api-key fake", "CHAT_TEMPLATE_KWARGS": "{\"token\": \"fake\", \"n\": 1}",
        "PAGE_URL": "http://me:fake@host/", "ALIAS": "", "FIELD_OF_TOMORROW": "fake", "OTHER_OF_TOMORROW": 5, "EMPTY_OF_TOMORROW": "", "NONE_OF_TOMORROW": null}}]}]});
    let kept = answer.clone();
    let seen = sight().seen(&answer);
    assert_eq!(
        seen["nodes"][0]["servers"][0]["slotConfig"],
        json!({
            "RUNNER": "custom", "MODEL_FILE": "maker/a.gguf", "CTX_SIZE": "4096", "PORT": 22_004, "API_KEY": "‹hidden›", "API_KEY_FILE": "/keys.txt",
            "ENV": "HF_TOKEN=‹hidden›,‹hidden›\nCUDA_VISIBLE_DEVICES=0,1\nDEVICE = cuda:1,LABEL=‹hidden›\n‹hidden›\nEMPTY=",
            "COMMAND": "bash ‹hidden›", "EXTRA_ARGS": "‹hidden›", "CHAT_TEMPLATE_KWARGS": "{\"token\": \"‹hidden›\", \"n\": 1}",
            "PAGE_URL": "http://me:‹hidden›@host/", "ALIAS": "", "FIELD_OF_TOMORROW": "‹hidden›", "OTHER_OF_TOMORROW": "‹hidden›",
            "EMPTY_OF_TOMORROW": "", "NONE_OF_TOMORROW": null
        })
    );
    assert_eq!(answer, kept, "the picture the readers share is as it was");
}

#[test]
fn a_card_s_variable_is_told_only_where_its_value_is_a_card_s() {
    let seen = |env: &str| sight().seen(&json!({"slotConfig": {"ENV": env}}))["slotConfig"]["ENV"].clone();
    for open in [
        "CUDA_VISIBLE_DEVICES=1",
        "TTS_DEVICE=cpu",
        "DEVICE=\"cuda:0\"",
        "CUDA_VISIBLE_DEVICES=GPU-1a2b",
        "CUDA_VISIBLE_DEVICES=",
    ] {
        assert_eq!(seen(open), json!(open), "{open}");
    }
    for (env, said) in [
        ("DEVICE=hf_fakefake", "DEVICE=‹hidden›"),
        ("DEVICE=a/b?c", "DEVICE=‹hidden›"),
        ("CUDA_DEVICE_ORDER=PCI_BUS_ID", "CUDA_DEVICE_ORDER=‹hidden›"),
        ("CUDA_VISIBLE_DEVICES=0,fake,1", "CUDA_VISIBLE_DEVICES=0,‹hidden›,‹hidden›"),
        ("just fake words", "‹hidden›"),
        ("bad-name=fake", "‹hidden›"),
    ] {
        assert_eq!(seen(env), json!(said), "{env}");
    }
}

#[test]
fn a_line_is_told_by_its_program_alone() {
    let seen = |line: &str| sight().seen(&json!({"savedCommand": line}))["savedCommand"].as_str().unwrap().to_string();
    for (line, said) in [
        ("run", "run"),
        ("/opt/x/bin/vllm serve --api-key fake", "vllm ‹hidden›"),
        ("export HF_TOKEN=fake\nexec '{home}/bin/serve' --port 1", "serve ‹hidden›"),
        ("cd /srv/fake && HF_TOKEN=fake A=1 python3 serve.py", "python3 ‹hidden›"),
        ("API_KEY= fake run", "‹hidden›"),
        ("env -u fake run", "‹hidden›"),
        ("hf_fakefake run", "‹hidden›"),
        ("$FAKE run", "‹hidden›"),
        ("run 'fake", "‹hidden›"),
        ("HF_TOKEN=fake", "‹hidden›"),
        ("", ""),
    ] {
        assert_eq!(seen(line), said, "{line}");
    }
}

#[test]
fn a_build_of_an_own_command_is_labelled_by_its_program_and_another_by_its_model() {
    let seen = |config: Value, line: &str| {
        let row = json!({"slotConfig": config, "savedCommand": line, "cellLabel": "serve.py --speaker fake"});
        sight().seen(&row)["cellLabel"].clone()
    };
    assert_eq!(seen(json!({"RUNNER": " Custom"}), "python3 serve.py --speaker fake"), json!("python3 ‹hidden›"));
    assert_eq!(seen(json!({"CELL_KIND": "command"}), "run"), json!("run"));
    assert_eq!(seen(json!({"RUNNER": "vllm"}), "vllm serve m"), json!("serve.py --speaker fake"), "negative: a model's name");
    let alone = sight().seen(&json!({"slotConfig": {"RUNNER": "custom"}, "cellLabel": "fake"}));
    assert_eq!(alone["cellLabel"], json!("‹hidden›"), "with no line beside it the label is hidden");
}

/// Of a command that only starts a machine names the first letters of its line in the place of a model. A build with a record is named by it.
#[test]
fn the_line_of_a_start_in_the_place_of_a_model_is_hidden_whole() {
    let seen = |row: &Value| sight().seen(&json!({"nodes": [{"servers": [row]}]}))["nodes"][0]["servers"][0].clone();
    let named = |model: &str, path: &str, settings: &Value| json!({"model": model, "modelPath": path, "slotConfig": settings});
    let (nobody_s, hidden) = (json!({}), ViewerSight::MARK);
    for line in
        ["HF_TOKEN=fake /srv/run --port 1", "run 'cut", "HF_TOKEN=fake", "http://host/run", "sk-fakefake", "run?key=fake", "••••"]
    {
        assert_eq!(seen(&named(line, line, &nobody_s)), named(hidden, hidden, &nobody_s), "{line}");
        assert_eq!(
            seen(&json!({"id": "c1", "modelPath": line})),
            json!({"id": "c1", "modelPath": hidden}),
            "{line}: in a machine's record"
        );
    }
    for row in [
        named("hf_long_name", "maker/hf_long_name.gguf", &nobody_s),
        named("", "", &nobody_s),
        named("a b", "my maker/a b.gguf", &json!({"MODEL_FILE": "my maker/a b.gguf"})),
        json!({"model": "HF_TOKEN=fake run"}),
    ] {
        assert_eq!(seen(&row), row, "negative: a path, a name a record says, the model of a request");
    }
}

/// The controller lays the values of a build over its settings by the role of each alias, and the pages draw the build by them. The words of two roles
/// stand in the row of the build as well.
#[test]
fn a_role_s_word_is_told_as_the_value_of_its_alias_is() {
    let seen = |flag: &str, row: &Value| {
        let held = |role: &str, flag: &str| json!({"role": role, "commands": {"E1": {"words": [flag, "{v}"]}}});
        let entries = json!({"u-ctx": held("context", "--ctx"), "u-gib": held("experts-in-ram-gib", "--ram-gib"),
                             "u-type": held("draft-type", flag), "u-tongue": held("target-language", flag)});
        ViewerSight::of("/api/topology", json!({"paramEntries": entries}).as_object().unwrap()).unwrap().seen(row)
    };
    let row = json!({"slotConfig": {"roleWords": {"context": "8192", "experts-in-ram-gib": null, "draft-type": "fake", "threads": "fake"}},
                     "specType": "fake", "cellMeta": {"targetLang": "fake", "title": "A cell"}});
    assert_eq!(
        seen("--auth", &row),
        json!({"slotConfig": {"roleWords": {"context": "8192", "experts-in-ram-gib": null, "draft-type": "‹hidden›", "threads": "‹hidden›"}},
               "specType": "‹hidden›", "cellMeta": {"targetLang": "‹hidden›", "title": "A cell"}}),
        "what the build says nothing of stays so, and a role no alias is known to hold is hidden"
    );
    let mut told = row.clone();
    told["slotConfig"]["roleWords"]["threads"] = json!("‹hidden›");
    assert_eq!(seen("--say", &row), told, "negative: the holders give their values to no secret");
    let own = json!({"specType": "draft-mtp", "cellMeta": {"targetLang": "deu"}});
    assert_eq!(sight().seen(&own), own, "negative: where no alias holds the role, the word is not of a value");
}

/// Where the parts of a build lie is told by the numbers of the cards, and how a pair of cards shares a model by its mode: no other word is.
#[test]
fn the_cards_of_a_build_s_parts_are_told() {
    let seen = |layout: Value| sight().seen(&json!({"slotConfig": {"trainLayout": layout}}))["slotConfig"]["trainLayout"].clone();
    for told in [json!({"projector": 0, "draft": 1}), json!({"cards": [1, 0], "mode": "peer", "shares": [3.5, 1]}), json!({})] {
        assert_eq!(seen(told.clone()), told);
    }
    let odd = json!({"mode": "fake", "projector": "fake", "cards": ["fake", 1]});
    let told = json!({"mode": "‹hidden›", "projector": "‹hidden›", "cards": ["‹hidden›", 1]});
    assert_eq!(seen(odd), told, "negative: a word that is no mode");
}

#[test]
fn a_value_is_told_where_no_command_of_its_alias_gives_a_secret() {
    let values = json!({"u-ctx": 4096, "u-key": "fake", "u-env": "fake", "u-short": "fake", "u-placed": "fake", "u-none": "fake", "u-old": "fake",
                        "u-gone": 5, "u-empty": ""});
    let told = json!({"u-ctx": 4096, "u-key": "‹hidden›", "u-env": "‹hidden›", "u-short": "‹hidden›", "u-placed": "‹hidden›", "u-none": "‹hidden›",
                      "u-old": "‹hidden›", "u-gone": "‹hidden›", "u-empty": ""});
    let seen =
        sight().seen(&json!({"slotValues": values, "sets": [{"values": values, "seed": null}], "makerNow": {"m": values}}));
    assert_eq!(seen, json!({"slotValues": told, "sets": [{"values": told, "seed": null}], "makerNow": {"m": told}}));
    let seen = sight().seen(&json!({"slotValues": {"u-ctx": "http://me:fake@host"}}));
    assert_eq!(seen["slotValues"]["u-ctx"], json!("http://me:‹hidden›@host"), "an open value loses the secret inside it");
    let seen = ViewerSight::default().seen(&json!({"slotValues": {"u-ctx": 4096}}));
    assert_eq!(seen["slotValues"]["u-ctx"], json!("‹hidden›"), "negative: with no dictionary read, no value is told");
}

#[test]
fn an_engine_s_words_are_marked_and_what_the_board_counts_by_stays() {
    let row = json!({
        "phase": "error", "lastError": "fake", "startingTail": "fake", "commandHistory": [{"command": "fake", "env": "", "ts": 100}],
        "crash": {"count": 3, "at": "t", "kind": "memory", "reason": "fake", "tail": "fake", "startFailed": "fake", "refused": {"error": "fake", "key": "k", "params": {"cell": "c1", "error": "fake"}}},
        "status": {"phase": "starting", "progressNote": "n", "lastError": {"detail": "fake", "tail": ""}},
        "startRefusal": {"error": "fake", "key": "bvNotNumber", "params": {"value": "fake", "alias": "u-ctx"}, "at": 5},
        "ownLine": {"refusal": null}, "loadFailures": [{"file": "a.gguf", "error": "missing tensor", "line": "fake"}],
        "onDemand": {"group": "g1", "state": "failed", "why": "fake"}, "run": {"state": "failed", "error": "fake"}, "last": null
    });
    assert_eq!(
        sight().seen(&json!({"cells": {"box": [row]}}))["cells"]["box"][0],
        json!({
            "phase": "error", "lastError": "‹hidden›", "startingTail": "‹hidden›", "commandHistory": [{"command": "‹hidden›", "env": "", "ts": 100}],
            "crash": {"count": 3, "at": "t", "kind": "memory", "reason": "‹hidden›", "tail": "‹hidden›", "startFailed": "‹hidden›",
                      "refused": {"error": "‹hidden›", "key": "k", "params": {"cell": "c1", "error": "‹hidden›"}}},
            "status": {"phase": "starting", "progressNote": "n", "lastError": {"detail": "‹hidden›", "tail": ""}},
            "startRefusal": {"error": "‹hidden›", "key": "bvNotNumber", "params": {"value": "‹hidden›", "alias": "u-ctx"}, "at": 5},
            "ownLine": {"refusal": null}, "loadFailures": [{"file": "a.gguf", "error": "missing tensor", "line": "‹hidden›"}],
            "onDemand": {"group": "g1", "state": "failed", "why": "‹hidden›"}, "run": {"state": "failed", "error": "‹hidden›"}, "last": null
        })
    );
}

/// A name, a password, a path and a parameter of an address may each be a key: where the server is stays. The words an installation ended in are its
/// programs' own, and the addresses they went to stand among them.
#[test]
fn of_an_address_is_told_where_its_server_is() {
    let board = |address: &str, client: &str, error: &str| {
        json!({
            "cloudAccounts": [{"id": "a", "name": "A", "baseUrl": address, "oauthConfig": {"tokenUrl": address, "clientId": client}}, {"baseUrl": "", "oauthConfig": {}}],
            "cloudProviderPresets": [{"baseUrl": "https://api.example.org/v1", "oauth": {"tokenUrl": "https://api.example.org/token"}}],
            "hosts": [{"installedEngines": [
                {"engine": "s", "version": "1", "source": {"git": {"url": address, "tag": "v1", "commit": "c"}}, "error": error},
                {"engine": "s", "version": "2", "source": {"archive": {"url": address, "sha256": "d", "version": "2"}}, "error": ""},
                {"engine": "s", "version": "3", "source": {"pip": {"packages": ["sierra==3"]}}, "error": ""}]}]
        })
    };
    let address = "https://me:fake@host:8443/fake/v1?api_key=fake";
    assert_eq!(sight().seen(&board(address, "fake", "fake")), board("https://host:8443", "‹hidden›", "‹hidden›"));
    assert_eq!(sight().seen(&board("git@host:fake/x.git", "", "")), board("‹hidden›", "", ""), "negative: no address of the web");
    let none: Value = json!({});
    let seen = |path: &str, answer: &Value| ViewerSight::of(path, none.as_object().unwrap()).unwrap().seen(answer);
    let machine = |url: &str, error: &str| json!({"ok": true, "machines": [{"hostId": "box", "installed": [{"engine": "s", "source": {"git": {"url": url}}, "error": error}]}]});
    assert_eq!(seen("/api/engines/installed", &machine(address, "fake")), machine("https://host:8443", "‹hidden›"));
    let catalog = |url: &str, unread: &str| json!({"engines": [{"id": "s", "unreadable": unread, "added": {"from": "link", "link": {"url": url, "tag": "v1"}}}, {"id": "t", "added": false}]});
    assert_eq!(seen("/api/engine-catalog", &catalog(address, "fake")), catalog("https://host:8443", "‹hidden›"));
}

#[test]
fn an_alias_is_told_with_its_commands_and_without_the_secrets_in_them() {
    let commands = json!({"E1": {"words": ["--api-key", "fake", "--ctx", "{v}"], "choices": ["1", "2"], "places": {"ram": ["--hf-token=fake", "{v}"]}},
                          "E2": {"on": ["--auth", "fake"], "off": []}});
    let told = json!({"E1": {"words": ["--api-key", "‹hidden›", "--ctx", "{v}"], "choices": ["‹hidden›", "‹hidden›"], "places": {"ram": ["--hf-token=‹hidden›", "{v}"]}},
                      "E2": {"on": ["--auth", "‹hidden›"], "off": []}});
    let plain = json!({"E1": {"words": ["--ctx", "{v}"], "choices": ["1", "2"]}});
    let mut closed = plain.clone();
    closed["E1"]["choices"] = json!(["‹hidden›", "‹hidden›"]);
    let notes = json!([{"value": "fake", "note": "fake"}]);
    let alias =
        |id: &str, commands: &Value, notes: &Value| json!({"id": id, "name": "N", "commands": commands, "valueNotes": notes});
    let offer = |alias: &str, command: &Value| json!({"alias": alias, "command": command, "state": "waiting"});
    let seen = sight().seen(&json!({
        "aliases": [alias("u-ctx", &plain, &json!([{"value": "4096", "note": "enough"}])), alias("u-key", &commands, &notes)],
        "engineIds": [{"commandOffers": [offer("u-ctx", &plain), offer("u-ctx", &commands), offer("u-gone", &plain),
                                         {"alias": "u-key", "none": "It takes none.", "state": "taken"}]}]
    }));
    assert_eq!(
        seen,
        json!({
            "aliases": [alias("u-ctx", &plain, &json!([{"value": "4096", "note": "enough"}])),
                        alias("u-key", &told, &json!([{"value": "‹hidden›", "note": "‹hidden›"}]))],
            "engineIds": [{"commandOffers": [offer("u-ctx", &plain), offer("u-ctx", &told), offer("u-gone", &closed),
                                             {"alias": "u-key", "none": "It takes none.", "state": "taken"}]}]
        })
    );
}

/// A person's own words are told, and a key among them is not: it is known by its first letters. What a refusal is told with is read by its own rows.
#[test]
fn what_a_person_wrote_is_told_without_the_keys_in_it() {
    let told = |key: &str| {
        let words = |of: &str| json!(format!("For the night, {of} asks with {key}."));
        json!({
            "cellNotes": {"c1": words("a build")}, "cellModelNotes": {"c1": words("a model")}, "notes": {"maker": words("a model")},
            "params": {"maker": words("a model")}, "comments": {"maker": words("a model")},
            "aliases": [{"id": "u-key", "comment": words("an alias")}], "engines": [{"id": "s", "note": words("an engine")}]
        })
    };
    assert_eq!(sight().seen(&told("sk-fakefake")), told("‹hidden›"));
    let refusal = |value: &str| json!({"error": "that fits nothing", "key": "k", "params": {"value": value, "limit": 5}});
    assert_eq!(sight().seen(&refusal("fake")), refusal("‹hidden›"), "negative: a value a refusal repeats is hidden whole");
}

/// A port of the kind before aliases keeps its key in its route.
#[test]
fn the_key_of_a_port_is_hidden_in_whichever_row_it_stands() {
    let port = |key: &str| json!({"proxies": [{"id": "client-a", "label": "Client A", "apiKey": key}]});
    assert_eq!(sight().seen(&port("fake")), port("‹hidden›"));
    assert_eq!(sight().seen(&port("")), port(""), "negative: a port with no key says so");
}

/// A refusal of the caravan's own is told as it is, and the page reads it; a start that failed says the engine's words, and another server may repeat a key.
#[test]
fn what_a_group_s_output_says_of_a_start_that_failed_is_the_engine_s_and_the_rest_is_the_caravan_s() {
    let mark = |state: &str, why: &str| json!({"onDemand": {"group": "g1", "state": state, "why": why}});
    assert_eq!(sight().seen(&mark("failed", "fake")), mark("failed", "‹hidden›"));
    assert_eq!(sight().seen(&mark("off", "switched off")), mark("off", "switched off"));
}

#[test]
fn what_an_installation_prints_is_told_but_for_the_keys_in_it() {
    let none: Value = json!({});
    let printed = |secret: &str| {
        json!({"running": true, "rc": null, "tag": "v1", "error": format!("no such key: {secret}"), "startedAt": 100,
               "lines": [format!("Cloning https://me:{secret}@host/x.git"), format!("+ pip install --token {secret} vllm"), "it's 12 % done", 3]})
    };
    let driver = ViewerSight::of("/api/gpu-driver", none.as_object().unwrap()).unwrap();
    assert_eq!(
        driver.seen(&json!({"job":{"error":"no such key: sk-fakefake"}})),
        json!({"job":{"error":"no such key: ‹hidden›"}})
    );
    for path in ["/api/fleet/llama-update-status", "/api/fleet/vllm/update-status", "/api/gpu-driver/update-status"] {
        let sight = ViewerSight::of(path, none.as_object().unwrap()).unwrap();
        assert_eq!(sight.seen(&printed("sk-fakefake")), printed("‹hidden›"), "{path}");
    }
}

/// The strip of a card names an assembly the caravan had no record of by the words of its machine, which the journal of an older release may hold a piece
/// of: nobody can tell it from a name.
#[test]
fn a_run_no_record_names_is_told_without_its_name() {
    let none: Value = json!({});
    let sight = ViewerSight::of("/api/machine-runs", none.as_object().unwrap()).unwrap();
    let day = |kept: bool, name: &str| {
        let run = json!({"cellId": "c1", "name": name, "kept": kept, "cards": [0], "from": 100, "to": null, "former": false});
        json!({"ok": true, "revision": "1-2-3", "runs": [run], "gaps": [{"from": 1, "to": 2, "silent": "machine"}], "failed": false})
    };
    for name in ["serve --api-key fake", "HF_TOKEN=fake", "fake", "••••"] {
        assert_eq!(sight.seen(&day(false, name)), day(false, "‹hidden›"), "{name}");
    }
    for name in ["qwen-Q4", "My voice server"] {
        assert_eq!(sight.seen(&day(true, name)), day(true, name), "negative: a record says {name}");
    }
}

#[test]
fn why_a_list_does_not_read_is_told_whole() {
    for file in ["agent-proxies.json", "cloud-providers.json", "provider-secrets.json"] {
        let path = Path::new("/data/config").join(file);
        let broken = Unread::of(&path, "expected `,` or `}` at line 3 column 5".to_string());
        for unread in [broken, Unread::gone(&path)] {
            let mut said = unread.refusal().answer();
            said["known"] = json!(false);
            let board = json!({"unreadLists": {"keys": said}});
            assert_eq!(sight().seen(&board), board, "a place in the file and never a word of it");
        }
    }
}

#[test]
fn an_answer_of_no_build_goes_as_it_is() {
    let none: Value = json!({});
    for path in ["/api/models", "/api/models/freshness", "/openapi.json", "/api/topology/x"] {
        assert!(ViewerSight::of(path, none.as_object().unwrap()).is_none(), "negative: {path} goes as it is");
    }
}

#[test]
fn nomination_checks_show_the_card_name_as_the_viewer_reads_it() {
    let view = ViewerSight::of("/api/nominations", &Default::default()).unwrap();
    let seen = view.seen(&json!({"check":{"offers":{"p":{"cards":["Green sk-zq7-sample"]}}}}));
    assert!(!seen.to_string().contains("sk-zq7-sample"));
    assert!(seen.to_string().contains("Green"));
}

/// Its results stand in the windows of an administrator alone (#793).
#[test]
fn a_hidden_participant_does_not_say_to_a_viewer_what_it_keeps() {
    let view = ViewerSight::of("/api/nominations", &Default::default()).unwrap();
    let told = json!({"participants": {"p": {"id": "p", "file": "Amber", "hidden": true, "kept": {"solved": 3, "asked": 4, "tasks": ["t1"]}}}});
    assert_eq!(view.seen(&told), json!({"participants": {"p": {"id": "p", "file": "Amber", "hidden": true}}}));
}
