//! Versions taken away with their folders and their engine IDs.

use super::*;
use crate::tests::StandIn;
use std::sync::Mutex;
use std::time::Duration;

/// The scout of one machine of the yard. It says which versions it has, and takes one away as it is asked: once the test lets go of `hold`, and unless
/// the test told it to refuse that version.
struct Scout {
    stand_in: StandIn,
    has: Arc<Mutex<Vec<String>>>,
    refuses: Arc<Mutex<BTreeMap<String, String>>>,
    hold: Arc<Mutex<()>>,
}

impl Scout {
    /// Machine `name` of `yard` with `versions`, by its scout and by the record of it.
    fn at(yard: &Yard, name: &'static str, versions: &[&str]) -> Self {
        let has = Arc::new(Mutex::new(versions.iter().map(ToString::to_string).collect::<Vec<_>>()));
        let refuses = Arc::new(Mutex::new(BTreeMap::<String, String>::new()));
        let hold = Arc::new(Mutex::new(()));
        let (mine, refusing, held) = (Arc::clone(&has), Arc::clone(&refuses), Arc::clone(&hold));
        let answer = |status: &str, body: &Value| {
            StandIn::answer(status, "Content-Type: application/json\r\n", body.to_string().as_bytes())
        };
        let stand_in = StandIn::scout(&name.to_lowercase(), move |request| {
            let list = || Self::list(name, &mine.lock().unwrap());
            match request.split_whitespace().nth(1).unwrap_or_default() {
                "/api/engines/uninstall" => {
                    let asked: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
                    let version = asked["version"].as_str().unwrap().to_string();
                    drop(held.lock().unwrap());
                    if let Some(words) = refusing.lock().unwrap().get(&version) {
                        return answer("409 Conflict", &json!({"error": words}));
                    }
                    mine.lock().unwrap().retain(|one| *one != version);
                    answer(
                        "200 OK",
                        &json!({"ok": true, "removed": format!("/home/u/engines/sierra/{version}"), "installed": list()}),
                    )
                }
                "/api/state" => {
                    let host = json!({"id": name.to_lowercase(), "name": name});
                    answer(
                        "200 OK",
                        &json!({"controllerUrl": "http://controller", "host": host, "scoutVersion": "2.80.0", "installedEngines": list()}),
                    )
                }
                other => answer("404 Not Found", &json!({"error": other})),
            }
        });
        Self::record(yard, name, versions, stand_in.address());
        Self { stand_in, has, refuses, hold }
    }

    fn record(yard: &Yard, name: &str, versions: &[&str], address: &str) {
        yard.app.admin.saving(|doc| {
            let mut record = Yard::machine(name, versions);
            Coerce::put(&mut record, "agentUrl", json!(address));
            Topology::of(doc).hosts().insert(name.to_lowercase(), record);
        });
    }

    fn list(name: &str, versions: &[String]) -> Value {
        Yard::machine(name, &versions.iter().map(String::as_str).collect::<Vec<_>>())["installedEngines"].clone()
    }

    fn has(&self) -> Vec<String> {
        self.has.lock().unwrap().clone()
    }

    /// The versions it was asked to take away.
    fn asked_to_remove(&self) -> usize {
        self.stand_in.targets().iter().filter(|target| *target == "/api/engines/uninstall").count()
    }
}

/// The request to remove `versions`, each with the engine IDs the strip says of it.
fn removal(yard: &Yard, versions: &[&str]) -> Value {
    let of = |version: &&str| {
        let ids: Vec<Value> = yard.version(version)["ids"].as_array().unwrap().iter().map(|id| id["rowId"].clone()).collect();
        json!({"version": version, "rowIds": ids})
    };
    json!({"engine": "sierra", "versions": versions.iter().map(of).collect::<Vec<_>>()})
}

/// What is kept of the removal once its thread ended.
fn ended(yard: &Yard) -> Value {
    for _ in 0..2_000 {
        if yard.app.engine_moves.now().is_empty() {
            return yard.told()["removal"].clone();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the removal goes on for more than 10 s: {}", yard.told()["removal"]);
}

fn removed(yard: &Yard, versions: &[&str]) -> Value {
    yard.moves().remove(&removal(yard, versions), "tester").unwrap();
    ended(yard)
}

fn numbers(yard: &Yard) -> Vec<String> {
    yard.app
        .admin
        .read(|doc| doc["engineIds"]["ids"].as_array().unwrap().iter().map(|row| Coerce::text(row.get("number"))).collect())
}

/// The folders, the engine IDs, their commands and their launch lines go; what they held is said; the builds that went from them have no way back.
#[test]
fn old_versions_go_with_their_folders_and_everything_their_engine_ids_kept() {
    let yard = Yard::new("removal-two");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.8.0", "0.10.0"]);
    yard.moved(&[NIGHT, DAY, DAWN]);
    assert_eq!(
        removed(&yard, &["0.8.0", "0.6.0"]),
        json!({"at": 5_000, "done": [{"version": "0.8.0", "bytes": 300}, {"version": "0.6.0", "bytes": 300}], "left": []})
    );
    assert_eq!(scout.has(), ["0.10.0"]);
    assert_eq!(numbers(&yard), ["E2"]);
    let commands = |alias: &str| {
        yard.app.admin.read(|doc| doc["paramEntries"][alias]["commands"].as_object().unwrap().keys().cloned().collect::<Vec<_>>())
    };
    assert_eq!((commands("u-ctx"), commands("u-kv")), (vec!["E2".to_string()], Vec::new()));
    let told = yard.told();
    let versions: Vec<&Value> = told["versions"].as_array().unwrap().iter().map(|one| &one["version"]).collect();
    assert_eq!(versions, ["0.10.0"]);
    for build in told["last"]["builds"].as_array().unwrap() {
        assert_eq!((build["back"].clone(), build["held"]["key"].clone()), (json!(false), json!("engineMoveIdGone")));
    }
}

/// The rule of a needed version is asked before anything goes, for each version of the list: one that is needed refuses them all, and the machine is
/// not asked.
#[test]
fn a_version_somebody_needs_refuses_the_whole_list() {
    let yard = Yard::new("removal-held");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.8.0", "0.10.0"]);
    yard.moved(&[NIGHT, DAWN]);
    let before = yard.text();
    let (status, key, params) = Yard::refusal(yard.moves().remove(&removal(&yard, &["0.6.0", "0.8.0"]), "tester"));
    assert_eq!((status, key, params["builds"].as_str()), (409, "engineVersionHeld", "Day shift (c1a1b2c3d)"));
    yard.change(NIGHT, |slot| {
        slot["runsOn"] = json!({"number": "E1", "rowId": Yard::key("E1"), "engine": "sierra", "version": "0.8.0", "at": 4_000})
    });
    yard.app.admin.saving(|doc| {
        Topology::of(doc).hosts()["box"]["llamaNodes"] = json!([{"id": NIGHT, "running": true, "phase": "running", "pid": 41}]);
    });
    yard.moved(&[DAY]);
    let (status, key, params) = Yard::refusal(yard.moves().remove(&removal(&yard, &["0.8.0"]), "tester"));
    assert_eq!((status, key, params["builds"].as_str()), (409, "engineVersionRuns", "Night shift (c0a1b2c3d)"));
    assert_eq!((scout.stand_in.targets(), numbers(&yard).len(), before.contains("removal")), (Vec::new(), 3, false));
    assert!(yard.app.engine_moves.now().is_empty(), "a refused one holds no turn");
}

/// A version named twice would be said gone twice, in the strip and in the journal.
#[test]
fn a_version_named_twice_is_refused() {
    let yard = Yard::new("removal-twice");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.8.0", "0.10.0"]);
    yard.moved(&[DAWN]);
    let before = yard.text();
    let refused = yard.moves().remove(&removal(&yard, &["0.6.0", "0.6.0"]), "tester").unwrap_err();
    assert_eq!((refused.status, refused.message.as_str()), (400, "0.6.0 is asked twice"));
    assert_eq!((yard.text() == before, scout.asked_to_remove(), yard.app.engine_moves.now().len()), (true, 0, 0));
}

/// States 5 and 6 of the window, and what the page without a list asks (#760, step 3): one version by its name, an engine ID with no folder, a folder
/// with no engine ID, the only version of an engine.
#[test]
fn any_one_version_nobody_needs_goes() {
    let yard = Yard::new("removal-one");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.7.0", "0.8.0", "0.10.0"]);
    yard.app.admin.saving(|doc| {
        // Another engine with a version of the same name, its folder and its engine ID.
        let mut other = Yard::id("E5", "0.5.0", 5);
        other["engine"] = json!("tango");
        let ids = doc["engineIds"]["ids"].as_array_mut().unwrap();
        ids.extend([Yard::id("E4", "0.5.0", 4), other]);
        doc["engineIds"]["next"] = json!(6);
        let folder = json!({"engine": "tango", "version": "0.5.0", "state": "installed", "path": "/home/u/engines/tango/0.5.0", "sizeBytes": 900});
        Topology::of(doc).hosts()["box"]["installedEngines"].as_array_mut().unwrap().push(folder);
    });
    let rows = |numbers: &[&str]| numbers.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(removed(&yard, &["0.5.0"])["done"], json!([{"version": "0.5.0", "bytes": 0}]));
    assert_eq!((numbers(&yard), scout.asked_to_remove()), (rows(&["E2", "E1", "E3", "E5"]), 0));
    let both = removed(&yard, &["0.7.0"])["done"].clone();
    assert_eq!(
        both,
        json!([{"version": "0.5.0", "bytes": 0}, {"version": "0.7.0", "bytes": 300}]),
        "with the one before, until it is put away"
    );
    assert_eq!((numbers(&yard).len(), scout.has()), (4, rows(&["0.6.0", "0.8.0", "0.10.0"])));

    let yard = Yard::new("removal-only");
    let scout = Scout::at(&yard, "Box", &["0.10.0"]);
    yard.app.admin.saving(|doc| {
        doc["engineIds"]["ids"] = json!([Yard::id("E2", "0.10.0", 1)]);
        Topology::of(doc).slots().clear();
    });
    assert_eq!(removed(&yard, &["0.10.0"])["left"], json!([]));
    assert_eq!((numbers(&yard), scout.has()), (Vec::new(), Vec::new()));
}

/// The machine's own refusal — a cell the controller does not keep runs there on the version — keeps that version whole, its engine ID with it, and says the machine's words. The
/// next version of the list goes.
#[test]
fn a_version_its_machine_does_not_let_go_stays_whole_and_the_next_one_goes() {
    let yard = Yard::new("removal-refused");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.8.0", "0.10.0"]);
    scout
        .refuses
        .lock()
        .unwrap()
        .insert("0.8.0".to_string(), "the cell c22007 (held.gguf) runs on sierra@0.8.0: stop it first".to_string());
    yard.moved(&[NIGHT, DAY, DAWN]);
    let said = removed(&yard, &["0.8.0", "0.6.0"]);
    assert_eq!(said["done"], json!([{"version": "0.6.0", "bytes": 300}]));
    let left = &said["left"][0];
    assert_eq!(
        (left["version"].clone(), left["state"].clone(), left["bytes"].clone()),
        (json!("0.8.0"), json!("refused"), json!(300))
    );
    let words = "the cell c22007 (held.gguf) runs on sierra@0.8.0: stop it first";
    assert_eq!(
        left["why"],
        json!({"error": format!("Box: {words}"), "key": "engineMachineRefused", "params": {"host": "Box", "why": words}})
    );
    assert_eq!(
        (numbers(&yard), scout.has()),
        (vec!["E2".to_string(), "E1".to_string()], vec!["0.8.0".to_string(), "0.10.0".to_string()])
    );
    scout.refuses.lock().unwrap().clear();
    let again = removed(&yard, &["0.8.0"]);
    assert_eq!((again["done"].as_array().unwrap().len(), again["left"].clone()), (2, json!([])), "asked again, it goes");
}

/// Somebody deleted the folder at the machine since its last report: it is not asked for what is not there, and the engine ID goes. What the engine IDs
/// said of the files that are models goes with them: the library is looked at anew (#719).
#[test]
fn a_folder_that_is_gone_already_is_not_asked_for() {
    use crate::models::model_list::ModelList;
    let yard = Yard::new("removal-gone-already");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.8.0", "0.10.0"]);
    yard.moved(&[NIGHT, DAY]);
    let asked = removal(&yard, &["0.8.0"]);
    scout.has.lock().unwrap().retain(|version| version != "0.8.0");
    ModelList::of(&yard.app).rows();
    assert!(ModelList::of(&yard.app).last().is_some(), "the condition: the library was listed");
    yard.moves().remove(&asked, "tester").unwrap();
    assert_eq!(ended(&yard)["done"], json!([{"version": "0.8.0", "bytes": 300}]));
    assert_eq!((scout.asked_to_remove(), numbers(&yard)), (0, vec!["E2".to_string(), "E3".to_string()]));
    assert!(ModelList::of(&yard.app).last().is_none());
}

/// A machine that is off keeps the version on every machine: half a removal would leave folders nobody names.
#[test]
fn a_version_goes_from_no_machine_while_one_of_them_is_silent() {
    let yard = Yard::new("removal-silent");
    let scout = Scout::at(&yard, "Box", &["0.8.0", "0.10.0"]);
    let far = crate::fleet::refused::Refused::new();
    Scout::record(&yard, "Far", &["0.8.0"], &format!("http://{}", far.address()));
    yard.moved(&[NIGHT, DAY]);
    let said = removed(&yard, &["0.8.0"]);
    let left = &said["left"][0];
    assert_eq!(
        (left["state"].clone(), left["why"]["key"].clone(), left["why"]["params"].clone()),
        (json!("refused"), json!("engineMachineSilent"), json!({"host": "Far"}))
    );
    assert_eq!((said["done"].clone(), left["bytes"].clone()), (json!([]), json!(600)));
    assert_eq!((scout.asked_to_remove(), scout.has().len(), numbers(&yard).len()), (0, 2, 3));
}

/// A machine that does not let its folder go after another one did keeps it, and the engine ID stays. Asking again takes the rest.
#[test]
fn what_one_machine_kept_goes_when_it_is_asked_again() {
    let yard = Yard::new("removal-second-machine");
    let (near, far) = (Scout::at(&yard, "Box", &["0.8.0", "0.10.0"]), Scout::at(&yard, "Far", &["0.8.0"]));
    far.refuses.lock().unwrap().insert("0.8.0".to_string(), "its folder is busy".to_string());
    yard.moved(&[NIGHT, DAY]);
    let left = removed(&yard, &["0.8.0"])["left"][0].clone();
    assert_eq!(left["why"]["params"], json!({"host": "Far", "why": "its folder is busy"}));
    assert_eq!((near.has(), far.has(), numbers(&yard).len()), (vec!["0.10.0".to_string()], vec!["0.8.0".to_string()], 3));
    far.refuses.lock().unwrap().clear();
    assert_eq!(removed(&yard, &["0.8.0"])["left"], json!([]));
    assert_eq!((far.has().len(), near.asked_to_remove(), numbers(&yard).len()), (0, 1, 2));
}

/// Decision 6: the program ended after the folder went and before its engine ID did. The strip says that it stopped, and asking again ends it, with the
/// bytes that were said before.
#[test]
fn a_removal_the_program_did_not_end_is_ended_by_asking_again() {
    let yard = Yard::new("removal-stopped");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.10.0"]);
    yard.app.admin.saving(|doc| {
        Topology::of(doc).slots().clear();
        let left =
            [json!({"version": "0.8.0", "bytes": 700, "why": null}), json!({"version": "0.6.0", "bytes": 300, "why": null})];
        doc.insert("engineMoves".to_string(), json!({"sierra": {"removal": {"at": 4_000, "done": [], "left": left}}}));
    });
    let states: Vec<Value> = yard.told()["removal"]["left"].as_array().unwrap().iter().map(|one| one["state"].clone()).collect();
    assert_eq!(states, ["stopped", "stopped"]);
    let said = removed(&yard, &["0.8.0", "0.6.0"]);
    assert_eq!(
        (said["done"].clone(), said["left"].clone()),
        (json!([{"version": "0.8.0", "bytes": 700}, {"version": "0.6.0", "bytes": 300}]), json!([]))
    );
    assert_eq!((numbers(&yard), scout.has()), (vec!["E2".to_string()], vec!["0.10.0".to_string()]));
}

/// What a folder weighs is a figure the file does not keep over a restart (`HostFigures`): a removal taken up again before the machine said it says what the
/// one before did.
#[test]
fn a_removal_taken_up_before_the_folders_are_weighed_says_what_they_held() {
    let yard = Yard::new("removal-unweighed");
    let _scout = Scout::at(&yard, "Box", &["0.6.0", "0.10.0"]);
    yard.app.admin.saving(|doc| {
        let mut topology = Topology::of(doc);
        topology.slots().clear();
        for row in topology.hosts()["box"]["installedEngines"].as_array_mut().unwrap() {
            Coerce::take(row, "sizeBytes");
        }
        let left = [json!({"version": "0.6.0", "bytes": 700, "why": null})];
        doc.insert("engineMoves".to_string(), json!({"sierra": {"removal": {"at": 4_000, "done": [], "left": left}}}));
    });
    assert_eq!(yard.version("0.6.0")["folders"][0]["bytes"], 0, "the condition: nobody has said it yet");
    assert_eq!(removed(&yard, &["0.6.0"])["done"], json!([{"version": "0.6.0", "bytes": 700}]));
}

/// Decision 7: while folders go the document is free and the strip answers, says which version goes now and which waits, and nothing else of the engine
/// begins. A build put on the version meanwhile keeps its engine ID, and the words say that the folder is gone.
#[test]
fn a_removal_holds_neither_the_document_nor_the_page() {
    let yard = Yard::new("removal-slow");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.8.0", "0.10.0"]);
    yard.moved(&[NIGHT, DAY, DAWN]);
    let (asked, moving) = (removal(&yard, &["0.8.0", "0.6.0"]), yard.request(&[]));
    let stamp = yard.told()["stamp"].clone();
    let held = scout.hold.lock().unwrap();
    yard.moves().remove(&asked, "tester").unwrap();
    for _ in 0..2_000 {
        if scout.asked_to_remove() > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let states: Vec<Value> = yard.told()["removal"]["left"].as_array().unwrap().iter().map(|one| one["state"].clone()).collect();
    assert_eq!(states, ["now", "waits"]);
    let others = [
        yard.moves().remove(&asked, "tester"),
        yard.moves().go(&json!({"engine": "sierra", "to": moving["to"], "newest": "0.10.0", "builds": [{"cellId": DAY, "rowId": "x", "lost": [], "same": null}]})),
        yard.moves().back(&json!({"engine": "sierra", "at": 5_000})),
        yard.moves().strip(&json!({"engine": "sierra", "close": stamp})),
    ];
    for refused in others {
        assert_eq!(Yard::refusal(refused).1, "engineRemovalRuns");
    }
    yard.put_on(DAY, "E1");
    drop(held);
    let said = ended(&yard);
    let left = &said["left"][0];
    assert_eq!((left["version"].clone(), left["why"]["key"].clone()), (json!("0.8.0"), json!("engineVersionHeld")));
    assert!(left["why"]["error"].as_str().unwrap().ends_with("Its folder is removed already"), "{left}");
    assert_eq!(said["done"], json!([{"version": "0.6.0", "bytes": 300}]));
    assert_eq!((numbers(&yard), scout.has()), (vec!["E2".to_string(), "E1".to_string()], vec!["0.10.0".to_string()]));
}

/// What the window showed is not what stands: somebody gave the version another engine ID, or it is gone.
#[test]
fn a_version_that_is_not_what_was_seen_does_not_go() {
    let yard = Yard::new("removal-changed");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.8.0", "0.10.0"]);
    yard.moved(&[DAWN]);
    let asked = removal(&yard, &["0.6.0"]);
    yard.app.admin.saving(|doc| {
        doc["engineIds"]["ids"].as_array_mut().unwrap().push(Yard::id("E4", "0.6.0", 4));
        doc["engineIds"]["next"] = json!(5);
    });
    let nowhere = json!({"engine": "sierra", "versions": [{"version": "0.1.0", "rowIds": []}]});
    for (asked, version) in [(asked, "0.6.0"), (nowhere, "0.1.0")] {
        let (status, key, params) = Yard::refusal(yard.moves().remove(&asked, "tester"));
        assert_eq!((status, key, params["version"].as_str()), (409, "engineVersionChanged", version));
    }
    for wrong in [
        json!({"engine": "sierra"}),
        json!({"engine": "sierra", "versions": []}),
        json!({"engine": "sierra", "versions": [{"version": "0.6.0"}]}),
    ] {
        assert_eq!(yard.moves().remove(&wrong, "tester").unwrap_err().status, 400, "{wrong}");
    }
    assert_eq!(scout.stand_in.targets(), Vec::<String>::new());
}

/// The request is answered before the first folder goes, so its record says what was asked. How each version ended is a record of its own, with who
/// asked: in the word of the refusal and not in the machine's, which may name a file of a model.
#[test]
fn how_each_version_ended_is_in_the_trail_of_actions() {
    let yard = Yard::new("removal-trail");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.8.0", "0.10.0"]);
    scout.refuses.lock().unwrap().insert("0.6.0".to_string(), "the cell c22007 (held.gguf) runs on it".to_string());
    yard.moved(&[NIGHT, DAY, DAWN]);
    yard.clock.pass(60);
    removed(&yard, &["0.8.0", "0.6.0"]);
    let records = crate::store::journal::Journal::of(&yard.app).read(None, None, None).records;
    let record = |version: &str, outcome: Value| {
        json!({"at": 5_060, "kind": "route", "route": "/api/engine-moves/remove", "author": {"kind": "operator", "user": "tester", "at": 5_060},
               "target": {"engine": "sierra", "version": version}, "outcome": outcome})
    };
    let refused = json!({"ok": false, "status": 409, "error": "requestRefused"});
    assert_eq!(records, [record("0.6.0", refused), record("0.8.0", json!({"ok": true, "status": 200}))], "the newest first");
}

/// Settings loaded while a version goes (#772): the removal goes on, and the strip says how it ended. The one the file was saved with is of another day.
#[test]
fn a_removal_goes_on_over_a_settings_file_and_says_how_it_ended() {
    let yard = Yard::new("removal-loaded");
    let scout = Scout::at(&yard, "Box", &["0.6.0", "0.8.0", "0.10.0"]);
    yard.moved(&[NIGHT, DAY, DAWN]);
    let of_its_day = json!({"at": 4_000, "done": [], "left": [{"version": "0.6.0", "bytes": 300, "why": null}]});
    yard.app.admin.saving(|doc| Coerce::put(&mut doc["engineMoves"]["sierra"], "removal", of_its_day));
    let desk = crate::settings::SettingsBundle::of(&yard.app);
    let file = desk.export(false).unwrap();
    yard.app.admin.saving(|doc| Coerce::take(&mut doc["engineMoves"]["sierra"], "removal"));
    let held = scout.hold.lock().unwrap();
    yard.moves().remove(&removal(&yard, &["0.8.0"]), "tester").unwrap();
    for _ in 0..2_000 {
        if scout.asked_to_remove() == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(scout.asked_to_remove(), 1, "the condition: the machine takes it away now");
    desk.apply(&file, "").unwrap();
    drop(held);
    assert_eq!(ended(&yard), json!({"at": 5_000, "done": [{"version": "0.8.0", "bytes": 300}], "left": []}));
    assert_eq!(
        (scout.has(), numbers(&yard)),
        (vec!["0.6.0".to_string(), "0.10.0".to_string()], vec!["E2".to_string(), "E3".to_string()])
    );
}
