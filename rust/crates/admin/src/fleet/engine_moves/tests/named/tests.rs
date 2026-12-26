//! A version whose folder somebody names by its path in the words of a start: it is needed, whatever engine that start is of.

use super::*;
use crate::fleet::engine_installs::EngineInstalls;

/// A build that stands on no version of `sierra` with a folder to lose.
const GUEST: &str = "c4a1b2c3d";
/// The folder of 0.6.0 on one machine.
const FOLDER: &str = "/home/u/engines/sierra/0.6.0";

/// The yard with 0.6.0 free of builds, and `GUEST`, stopped, as `slot` says it.
fn with_guest(name: &str, slot: &Value) -> Yard {
    let yard = Yard::new(name);
    yard.put_on(DAWN, "E2");
    let mut guest = json!({"id": GUEST, "hostId": "box", "label": "Guest", "createdAt": 1, "updatedAt": 2});
    for (key, said) in slot.as_object().unwrap() {
        Coerce::put(&mut guest, key, said.clone());
    }
    yard.app.admin.saving(|doc| Topology::of(doc).put_slot(GUEST, guest));
    yard
}

/// A build of a typed command.
fn typed(command: &str) -> Value {
    json!({"config": {"RUNNER": "custom", "COMMAND": command}})
}

/// What the removal of 0.6.0 is refused with, by the strip and by the door of before alike: the key and whom it names.
fn refused(yard: &Yard) -> (String, String) {
    let ids: Vec<Value> = yard.version("0.6.0")["ids"].as_array().unwrap().iter().map(|id| id["rowId"].clone()).collect();
    let before = yard.text();
    let asked = json!({"engine": "sierra", "versions": [{"version": "0.6.0", "rowIds": ids}]});
    let (status, key, params) = Yard::refusal(yard.moves().remove(&asked, "tester"));
    assert_eq!((status, yard.text() == before), (409, true), "nothing went");
    let need = yard.app.admin.read(|doc| VersionNeed::of(&yard.app, doc, "sierra", "0.6.0")).unwrap();
    let door = need.none_needs("sierra", "0.6.0").unwrap_err().said.unwrap();
    assert_eq!((door.key, &door.params), (key, &params), "one rule for both doors");
    (key.to_string(), params["builds"].clone())
}

/// Who names the folder of `version`, as the window reads it: the engine ID that does, or none, the builds, and each place the path is typed in, its
/// kind and its name in one word.
fn named(yard: &Yard, version: &str) -> Value {
    let said = yard.version(version)["named"].clone();
    let place = |place: &Value| {
        let words = ["kind", "name"].into_iter().filter_map(|key| place[key].as_str());
        words.collect::<Vec<_>>().join(" ")
    };
    let one = |one: &Value| {
        let builds: Vec<Value> = one["builds"].as_array().unwrap().iter().map(|build| build["name"].clone()).collect();
        let places: Vec<String> = one["places"].as_array().unwrap().iter().map(place).collect();
        json!([one["number"], builds, places])
    };
    said.as_array().unwrap().iter().map(one).collect()
}

/// Each place a build itself says a path in. Its start takes files of the folder, whatever engine it is of, and the person who takes the path out has to
/// know where it is typed: the field, or the setting by the name it is known by. A command that is said from its working folder names nothing by itself: the
/// folder does.
#[test]
fn a_build_that_names_the_folder_itself_needs_the_version() {
    let settings = |runner: &str, field: &str, words: &str| json!({"config": {"RUNNER": runner, field: words}});
    let rooted = |field: &str, file: &str| settings("llama-server", field, &format!("{FOLDER}/{file}"));
    let valued = |alias: &str| json!({"engineId": "E2", "config": {"RUNNER": "sierra"}, "values": {alias: format!("{FOLDER}/chat.jinja")}});
    let served = |command: &str| json!({"config": {"RUNNER": "custom", "COMMAND": command, "WORKDIR": "~/engines/sierra/0.6.0"}});
    let places = [
        ("command", typed(&format!("bash {FOLDER}/serve.sh $PORT")), &["field COMMAND"][..]),
        (
            "own-words",
            settings("llama-server", "EXTRA_ARGS", &format!("--grammar-file '{FOLDER}/g.gbnf'")),
            &["field EXTRA_ARGS"],
        ),
        ("env", settings("vllm", "ENV", "A=1\nLD_LIBRARY_PATH=/x:~/engines/sierra/0.6.0:/y"), &["field ENV"]),
        ("workdir", served("./bin/server --port $PORT"), &["field WORKDIR"]),
        ("both", served(&format!("{FOLDER}/bin/server --port $PORT")), &["field COMMAND", "field WORKDIR"]),
        ("value", valued("u-kv"), &["value KV kind"]),
        // An alias somebody deleted has no name any more: the value stays in the build by the key of the record.
        ("value-of-none", valued("u-tpl"), &["value u-tpl"]),
        ("model", rooted("MODEL_FILE", "m.gguf"), &["field MODEL_FILE"]),
        ("pictures", rooted("MMPROJ_FILE", "mmproj.gguf"), &["field MMPROJ_FILE"]),
        ("template", rooted("CHAT_TEMPLATE_FILE", "chat.jinja"), &["field CHAT_TEMPLATE_FILE"]),
    ];
    for (place, slot, at) in places {
        let yard = with_guest(&format!("named-{place}"), &slot);
        let names: Vec<&str> = at.iter().map(|place| place.split_once(' ').unwrap().1).collect();
        let who = format!("Guest ({GUEST}): {}", names.join(", "));
        assert_eq!(refused(&yard), ("engineVersionNamed".to_string(), who), "{place}");
        assert_eq!(named(&yard, "0.6.0"), json!([[null, ["Guest"], at]]), "{place}");
        assert_eq!(yard.version("0.6.0")["named"][0]["builds"][0]["cellId"], GUEST);
        assert_eq!(named(&yard, "0.8.0"), json!([]), "{place}: another version is not named");
    }
    // Each build with the places of its own.
    let yard = with_guest("named-two", &served("./bin/server --port $PORT"));
    yard.change(NEW, |slot| slot["config"]["EXTRA_ARGS"] = json!(format!("--grammar-file {FOLDER}/g.gbnf")));
    let mut said = named(&yard, "0.6.0");
    said.as_array_mut().unwrap().sort_by_key(ToString::to_string);
    assert_eq!(said, json!([[null, ["Guest"], ["field WORKDIR"]], [null, ["New shift"], ["field EXTRA_ARGS"]]]));
    let (_, who) = refused(&yard);
    let mut who: Vec<&str> = who.split("; ").collect();
    who.sort_unstable();
    assert_eq!(who, [format!("Guest ({GUEST}): WORKDIR"), format!("New shift ({NEW}): EXTRA_ARGS")]);
    // Negative: a build that stands on the version needs it as it is, and is said once, whatever it names.
    let own = json!({"engineId": "E3", "config": {"RUNNER": "sierra"}, "values": {"u-tpl": format!("{FOLDER}/chat.jinja")}});
    let yard = with_guest("named-stands", &own);
    let said = yard.version("0.6.0");
    assert_eq!((&said["named"], &said["builds"][0]["cellId"]), (&json!([]), &json!(GUEST)));
}

/// A build may name the folder in a field that its form shows nobody: a word of its fields of before, once its engine ID starts builds from their settings
/// (#760). So each field is said with whether a build there keeps it, and each build with its engine: which fields the form of an engine has is the page's
/// to know. A build of an engine with no engine ID keeps every field.
#[test]
fn a_field_that_builds_on_the_engine_id_keep_no_more_is_said_so() {
    let line = |own: &str| format!("{{home}}/serve --port {{port}} --model {{model}} {{commands}}{own}");
    let on =
        |number: &str, field: &str| json!({"engineId": number, "config": {"RUNNER": "sierra", field: format!("{FOLDER}/x")}});
    let bare = |runner: &str, field: &str| json!({"config": {"RUNNER": runner, field: format!("{FOLDER}/x")}});
    let cases = [
        ("no-own-words", on("E2", "EXTRA_ARGS"), "", ("EXTRA_ARGS", false, "sierra")),
        ("own-words", on("E2", "EXTRA_ARGS"), " {extra}", ("EXTRA_ARGS", true, "sierra")),
        ("template", on("E2", "CHAT_TEMPLATE_FILE"), " {extra}", ("CHAT_TEMPLATE_FILE", false, "sierra")),
        ("variables", on("E2", "ENV"), "", ("ENV", true, "sierra")),
        ("model", on("E2", "MODEL_FILE"), "", ("MODEL_FILE", true, "sierra")),
        ("no-engine-id", bare("llama-server", "CHAT_TEMPLATE_FILE"), "", ("CHAT_TEMPLATE_FILE", true, "llama-server")),
        ("typed", bare("custom", "COMMAND"), "", ("COMMAND", true, "custom")),
    ];
    for (case, slot, own, (field, kept, engine)) in cases {
        let yard = with_guest(&format!("named-kept-{case}"), &slot);
        yard.app.admin.saving(|doc| doc["engineIds"]["ids"][1]["launch"]["command"] = json!(line(own)));
        let said = &yard.version("0.6.0")["named"][0];
        assert_eq!(said["places"], json!([{"kind": "field", "name": field, "kept": kept}]), "{case}");
        let guest = json!([{"cellId": GUEST, "name": "Guest", "hostId": "box", "running": false, "engine": engine}]);
        assert_eq!(said["builds"], guest, "{case}");
    }
    // Only a field is kept or not: a value stands in the settings, and a command on /params.
    let valued = json!({"engineId": "E2", "config": {"RUNNER": "sierra"}, "values": {"u-kv": format!("{FOLDER}/x")}});
    let said = with_guest("named-kept-value", &valued).version("0.6.0")["named"][0]["places"].clone();
    assert_eq!(said, json!([{"kind": "value", "name": "KV kind"}]));
}

/// The start line of another engine ID — of the engine's newer version too, copied from the old one with the path in it. Every build on that ID starts by
/// it, and the ID itself needs the folder while none is on it: the next one put there would not start.
#[test]
fn a_start_line_of_another_engine_id_that_names_the_folder_needs_the_version() {
    let yard = Yard::new("named-line");
    yard.put_on(DAWN, "E1");
    yard.app.admin.saving(|doc| {
        let ids = doc["engineIds"]["ids"].as_array_mut().unwrap();
        let line = format!("{FOLDER}/serve --host {{host}} --port {{port}} --model {{model}}");
        let mut other = Yard::id("E4", "1.0.0", 4);
        other["engine"] = json!("tango");
        ids.push(other);
        // Negative: the version's own engine ID, the third, goes with it, whatever its line names.
        for at in [1, 2, 3] {
            ids[at]["launch"]["command"] = json!(line);
        }
        doc["engineIds"]["next"] = json!(5);
    });
    assert_eq!(refused(&yard), ("engineVersionNamedByLine".to_string(), format!("E2: New shift ({NEW}); E4")));
    assert_eq!(named(&yard, "0.6.0"), json!([["E2", ["New shift"], ["line"]], ["E4", [], ["line"]]]));
}

/// The words of an alias's command on the engine ID a build starts on are said by its start, once it has a value for the alias. The words of the same
/// alias on the version's own engine ID are not: they go with it, or no version whose command names its folder could ever go.
#[test]
fn a_command_of_an_alias_that_names_the_folder_needs_the_version() {
    let yard = Yard::new("named-alias-command");
    yard.put_on(DAWN, "E2");
    let command = |number: &str, words: &str| {
        yard.app
            .admin
            .saving(|doc| doc["paramEntries"]["u-ctx"]["commands"][number] = json!({"words": ["--plugin", words, "{v}"]}));
    };
    command("E3", &format!("{FOLDER}/x.so"));
    assert_eq!(named(&yard, "0.6.0"), json!([]));
    command("E2", &format!("{FOLDER}/x.so"));
    let who = format!("E2 (Window): Dawn shift ({DAWN}), New shift ({NEW})");
    assert_eq!(refused(&yard), ("engineVersionNamedByCommand".to_string(), who));
    assert_eq!(
        named(&yard, "0.6.0"),
        json!([["E2", ["Dawn shift", "New shift"], ["command Window"]]]),
        "said once, by however many builds"
    );
    for cell in [DAWN, NEW] {
        yard.change(cell, |slot| slot["values"] = json!({}));
    }
    assert_eq!(named(&yard, "0.6.0"), json!([]), "no start says a command its build has no value for");
}

/// Only the folder, what is in it and what holds it: a version whose name goes on is another one, and what a run of before said is no start to come. A
/// folder a variable fills in may be this one. A program said by the end of its folder's path alone is no word of the version, though a model's folder is
/// told so (#768).
#[test]
fn another_folder_with_a_like_name_needs_nothing() {
    for words in [
        "~/engines/sierra/0.6.0-rc1/x",
        "~/engines/sierra/0.6.01",
        "~/my-engines/sierra/0.6.0/x",
        "serve --version 0.6.0",
        "../0.6.0/x --port $PORT",
        "$BIN/sierra/0.6.0/x --port $PORT",
        "sierra/0.6.0/x --port $PORT",
    ] {
        let yard = with_guest("named-not", &typed(words));
        yard.change(GUEST, |slot| slot["lastRun"] = json!({"engine": "E3", "at": 1, "line": format!("{FOLDER}/serve")}));
        assert_eq!(named(&yard, "0.6.0"), json!([]), "{words}");
        let need = yard.app.admin.read(|doc| VersionNeed::of(&yard.app, doc, "sierra", "0.6.0")).unwrap();
        need.none_needs("sierra", "0.6.0").unwrap();
    }
    for words in [
        "x=~/engines/sierra/0.6.0",
        "\"/srv/engines/sierra/0.6.0\"/x",
        "~/engines/sierra/$VERSION/x",
        "cd ~/engines/sierra && ./0.6.0/x",
    ] {
        let yard = with_guest("named-yes", &typed(words));
        assert_eq!(named(&yard, "0.6.0"), json!([[null, ["Guest"], ["field COMMAND"]]]), "{words}");
    }
}

/// The build names the folder no more, and its machine still keeps the start of before for its boot: that one is made anew too before the folder goes,
/// though it is of another engine. It said the folder in its own words, or by a command of the engine ID it was on.
#[test]
fn a_kept_start_that_names_the_folder_is_made_anew_whatever_its_engine() {
    use crate::tests::StandIn;
    let by_id = json!({"engineId": "E4", "config": {"RUNNER": "tango"}, "values": {"u-ctx": "4096"}});
    for (place, start) in [("own", typed("bash ~/engines/sierra/0.6.0/serve.sh $PORT")), ("id", by_id)] {
        let yard = with_guest(&format!("named-boot-{place}"), &typed("bash ~/serve.sh $PORT"));
        let answer = |body: &Value| StandIn::answer("200 OK", "Content-Type: application/json\r\n", body.to_string().as_bytes());
        let stand_in = StandIn::scout("box", move |request| match request.split_whitespace().nth(1).unwrap_or_default() {
            "/api/state" => {
                let kept = json!({GUEST: start, NEW: typed("bash ~/other.sh")});
                let list = Yard::machine("Box", &["0.6.0", "0.8.0", "0.10.0"])["installedEngines"].clone();
                answer(
                    &json!({"controllerUrl": "http://controller", "host": {"id": "box", "name": "Box"}, "scoutVersion": "2.80.0",
                               "installedEngines": list, "autostart": [GUEST, NEW], "autostartRequests": kept}),
                )
            }
            "/api/llama-node/autostart" => answer(&json!({"ok": true, "autostart": [GUEST, NEW]})),
            _ => answer(&json!({"ok": true, "removed": FOLDER, "installed": []})),
        });
        yard.app.admin.saving(|doc| {
            let mut other = Yard::id("E4", "1.0.0", 4);
            other["engine"] = json!("tango");
            doc["engineIds"]["ids"].as_array_mut().unwrap().push(other);
            doc["engineIds"]["next"] = json!(5);
            doc["paramEntries"]["u-ctx"]["commands"]["E4"] = json!({"words": ["--plugin", format!("{FOLDER}/x.so"), "{v}"]});
            Coerce::put(&mut Topology::of(doc).hosts()["box"], "agentUrl", json!(stand_in.address()));
        });
        assert_eq!(named(&yard, "0.6.0"), json!([]), "{place}: nobody names it now");
        EngineInstalls::of(&yard.app).uninstall(&json!({"hostId": "box", "engine": "sierra", "version": "0.6.0"})).unwrap();
        assert_eq!(
            stand_in.targets(),
            ["/api/state", "/api/pairing", "/api/llama-node/autostart", "/api/pairing", "/api/engines/uninstall"],
            "{place}: the one that names it, once"
        );
    }
}
