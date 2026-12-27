//! The reader door: what a body names is written, and what it does not name stays as the board holds it (issues #283 and #772).
use super::*;
use crate::common::stale_copy::StaleCopy;
use crate::fleet::machine_models::MachineOutputs;
use crate::fleet::machine_rows::MachineRows;
use crate::proxies::config::ProxiesConfig;
use crate::tests::{InTheWay, TestApp, TestFolder, put_down};
use std::collections::BTreeMap;
use std::os::unix::fs::MetadataExt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// An edit, by the words of the refusal it comes to.
type Refused<'a> = (&'a str, &'a dyn Fn() -> Result<Value, AppError>);

/// An edit made from the version it is told, by what it changes.
type Edit<'a> = (&'a str, &'a dyn Fn(&Value) -> Result<Value, AppError>);

/// A board whose cloud file names a reader the facts say takes pictures, as `pool_state`'s reading does.
fn board() -> (TestFolder, std::sync::Arc<crate::app::App>) {
    let folder = TestFolder::new("reader-bypass-door");
    let app = TestApp::over(&folder.path, &[]);
    let document = json!({
        "accounts": [{"id": "chatgpt-subscription", "accountType": "openai-subscription"}],
        "pools": [],
        "addedModels": {"chatgpt-subscription": ["gpt-6-luna", "gpt-6-nova"]},
    });
    put_down(&app.paths.cloud_providers_file, &document);
    put_down(&app.paths.provider_secrets_file, &json!({"chatgpt-subscription": "key"}));
    (folder, app)
}

fn held(app: &crate::app::App) -> Value {
    app.cloud_file.look().document.map_or_else(|| json!({}), |document| (*document).clone())
}

/// The bodies of the door and what the board holds after each, from the table the page builds them by (`save`).
const TABLE: &str = include_str!("../../../../../../contract/media_reader_board.json");

#[test]
fn what_a_body_does_not_name_stays_as_the_board_holds_it() {
    let (_folder, app) = board();
    let desk = PoolDesk::of(&app);
    let table: Value = serde_json::from_str(TABLE).unwrap();
    let cases = table["save"].as_array().unwrap();
    assert!(
        cases.iter().any(|case| case["body"].get("reader").is_none()),
        "a table that names the reader in every body holds nothing here"
    );
    for case in cases {
        // Another window has named this reader and turned the reading off since the page that sends the body read the board.
        desk.set_reader(&json!({"reader": "gpt-6-nova", "readerBypass": false})).unwrap();
        let answered = desk.set_reader(&case["body"]).unwrap();
        let file = held(&app);
        assert_eq!(file.get("reader").unwrap_or(&Value::Null), &case["holds"]["reader"], "{case}");
        assert_eq!(file["readerBypass"], case["holds"]["bypass"], "{case}");
        assert_eq!(answered, case["holds"]["reader"], "the answer is the name the board holds: {case}");
    }
}

// The row's place in a pool: before or after the one named, and the end when neither is said.

fn pool() -> Value {
    json!({"id": "p", "steps": [{"id": "r1"}, {"id": "r2"}, {"id": "r3"}]})
}
fn ids(pool: &Value) -> Vec<String> {
    pool["steps"].as_array().unwrap().iter().map(|r| Coerce::text(r.get("id"))).collect()
}

#[test]
fn a_row_lands_before_or_after_the_one_named() {
    let mut p = pool();
    PoolDesk::insert_row(&mut p, json!({"id": "new"}), Some(&json!({"row": "r2", "before": true})));
    assert_eq!(ids(&p), ["r1", "new", "r2", "r3"]);
    let mut p = pool();
    PoolDesk::insert_row(&mut p, json!({"id": "new"}), Some(&json!({"row": "r2", "before": false})));
    assert_eq!(ids(&p), ["r1", "r2", "new", "r3"]);
}

#[test]
fn without_a_place_or_with_a_gone_row_the_row_goes_to_the_end() {
    let mut p = pool();
    PoolDesk::insert_row(&mut p, json!({"id": "new"}), None);
    assert_eq!(ids(&p), ["r1", "r2", "r3", "new"]);
    let mut p = pool();
    PoolDesk::insert_row(&mut p, json!({"id": "new"}), Some(&json!({"row": "gone", "before": true})));
    assert_eq!(ids(&p), ["r1", "r2", "r3", "new"]);
}

// The edits of two hands, and a machine's reports beside them (issue #762): the file is changed by one of them at a time.

/// How many edits each of the two hands makes.
const EDITS: usize = 100;

/// A machine's record whose cell `c1` serves `model`.
fn serving(model: &str) -> Value {
    json!({"id": "alpha", "agentUrl": "http://alpha:1", "entryModels": [{"id": model, "copies": [{"id": "c1", "port": 22001}]}]})
}

/// Two pools: `std`, whose first row is the machine's model `one`, and `eco`, with one row of a key's model.
fn two_pools(folder: &TestFolder) -> std::sync::Arc<crate::app::App> {
    let app = TestApp::over(&folder.path, &[]);
    let machine = MachineOutputs::output_id("alpha", "one");
    let row = |id: &str, model: &str| json!({"id": id, "accountId": "key", "model": model, "enabled": true});
    let document = json!({
        "accounts": [{"id": "key", "type": "openai", "name": "Key", "baseUrl": "https://key.test/v1", "authMode": "apiKey"},
            {"id": "sub", "type": "openai", "name": "Sub", "accountType": "openai-subscription", "authMode": "oauth"}],
        "pools": [
            {"id": "std", "name": "Std", "contextAuto": true, "steps": [{"id": "r1", "output": machine, "outputName":"one", "enabled": true}, row("r2", "two"), row("r3", "three")]},
            {"id": "eco", "name": "Eco", "contextAuto": true, "steps": [row("r1", "four")]},
        ],
    });
    put_down(&app.paths.cloud_providers_file, &document);
    app
}

/// The keys' folder took no write, and an account was deleted: it left the list and every pool, and its key stayed in the file (issue #772).
#[test]
fn an_account_goes_with_its_key_or_stays_whole() {
    let folder = TestFolder::new("account-goes-whole");
    let app = two_pools(&folder);
    let (pools, keys) = (&app.paths.cloud_providers_file, &app.paths.provider_secrets_file);
    put_down(keys, &json!({"key": {"apiKey": "made-up"}, "sub": {"apiKey": "another"}}));
    let both = || (std::fs::read_to_string(pools).unwrap(), std::fs::read_to_string(keys).unwrap());
    let whole = both();
    for (file, why) in [(keys, "the key of key was not deleted, and the account stays: "), (pools, "")] {
        let in_the_way = InTheWay::of(file);
        let refused = PoolDesk::of(&app).remove_account("key").unwrap_err();
        drop(in_the_way);
        assert_eq!(refused.status, 500, "{}: {refused:?}", file.display());
        assert!(refused.message.starts_with(why) && refused.message.contains("directory"), "the cause is named: {refused:?}");
        let (list, kept) = both();
        assert_eq!((&list, serde_json::from_str::<Value>(&kept).unwrap()), (&whole.0, serde_json::from_str(&whole.1).unwrap()));
    }
    PoolDesk::of(&app).clone_test("sub").unwrap();
    let refused = PoolDesk::of(&app).remove_account("sub").unwrap_err();
    assert_eq!((refused.status, &app.secrets_file.read().unwrap().unwrap().0["sub"]), (409, &json!({"apiKey": "another"})));
    assert_eq!(
        PoolDesk::of(&app).remove_account("key").unwrap(),
        Some(json!({"apiKey": "made-up"})),
        "negative: nothing in the way"
    );
    assert_eq!(serde_json::from_str::<Value>(&both().1).unwrap(), json!({"sub": {"apiKey": "another"}}));
    assert!(!both().0.contains("\"key\""), "{}", both().0);
}

fn pool_named(app: &crate::app::App, id: &str) -> Value {
    PoolDesk::pool_of(&CloudData::of(app).load(), id).unwrap()
}

/// The first hand's edit `step`: the rows of `std` in another order, the pool sent with its rows as the page sends it.
fn sorted_as(step: usize) -> [&'static str; 3] {
    [["r1", "r2", "r3"], ["r3", "r1", "r2"], ["r2", "r3", "r1"]][step % 3]
}

/// The second hand's edit `step` of `eco` and its models, and whether the file holds it: a row more, a name, a level, a model's jobs.
fn second_hand(app: &crate::app::App, step: usize) -> bool {
    let (desk, model) = (PoolDesk::of(app), format!("m{step}"));
    match step % 4 {
        0 => {
            let kept = desk.add_row("eco", Some(&json!({"accountId": "key", "model": model})), None, None).unwrap();
            ids(&kept) == ids(&pool_named(app, "eco"))
        }
        1 => {
            desk.save_pool(&json!({"id": "eco", "name": format!("Eco {step}")}), None).unwrap();
            pool_named(app, "eco")["name"] == json!(format!("Eco {step}"))
        }
        2 => {
            // From the stop level of a new row up: a switch below it is raised to it.
            let pct = 10 + (step as i64) % 81;
            desk.set_level("sub", Some(&json!(model)), Some(&json!(18000)), Some(&json!(pct)), "switch").unwrap();
            desk.model_levels()["set"]["sub"][&model]["switchAt"]["18000"] == json!(pct)
        }
        _ => {
            desk.set_jobs("key", Some(&json!(model)), Some(&json!(["tts"]))).unwrap();
            held(app)["modelJobs"]["key"][&model] == json!(["tts"])
        }
    }
}

#[test]
fn edits_made_at_once_beside_a_machine_s_reports_all_reach_the_file() {
    let folder = TestFolder::new("pools-at-once");
    let app = two_pools(&folder);
    // What each writer did not find in the file right after it was saved: the first hand, the second, the machine.
    let lost: [Mutex<Vec<usize>>; 3] = Default::default();
    let miss = |who: usize, step: usize, held: bool| {
        if !held {
            lost[who].lock().unwrap().push(step);
        }
    };
    let (hands, reports) = (AtomicUsize::new(2), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for step in 0..EDITS {
                let steps: Vec<Value> = sorted_as(step).iter().map(|id| json!({"id": id})).collect();
                PoolDesk::of(&app).save_pool(&json!({"id": "std", "steps": steps}), None).unwrap();
                miss(0, step, ids(&pool_named(&app, "std")) == sorted_as(step));
            }
            hands.fetch_sub(1, Ordering::Relaxed);
        });
        scope.spawn(|| {
            (0..EDITS).for_each(|step| miss(1, step, second_hand(&app, step)));
            hands.fetch_sub(1, Ordering::Relaxed);
        });
        scope.spawn(|| {
            let names = ["one", "another"];
            while hands.load(Ordering::Relaxed) > 0 {
                let at = reports.fetch_add(1, Ordering::Relaxed);
                let (was, now) = (serving(names[at % 2]), serving(names[(at + 1) % 2]));
                MachineRows::of(&app).heard(&was, &now, std::slice::from_ref(&now)).unwrap();
                let std = pool_named(&app, "std");
                let row = std["steps"].as_array().unwrap().iter().find(|row| row["id"] == json!("r1")).unwrap();
                miss(2, at, row["output"] == json!(MachineOutputs::output_id("alpha", names[(at + 1) % 2])));
            }
        });
    });
    let reports = reports.into_inner();
    assert!(reports > 0, "the reports came beside the edits");
    let lost = lost.map(|steps| steps.into_inner().unwrap());
    let counts = lost.each_ref().map(Vec::len);
    assert_eq!(
        counts, [0; 3],
        "of {EDITS} and {EDITS} edits and {reports} reports, these were not in the file once saved: {lost:?}"
    );
}

/// The pools' file and its copies, each with what it holds, and the inode the file stands on: a write replaces it.
fn look(app: &crate::app::App) -> (BTreeMap<String, Vec<u8>>, u64) {
    let path = &app.paths.cloud_providers_file;
    let name = |file: &std::fs::DirEntry| file.file_name().to_string_lossy().into_owned();
    let files = std::fs::read_dir(path.parent().unwrap()).unwrap().flatten();
    let ours = files.filter(|file| name(file).starts_with("cloud-providers.json"));
    let held = ours.map(|file| (name(&file), std::fs::read(file.path()).unwrap()));
    (held.collect(), std::fs::metadata(path).unwrap().ino())
}

/// A previous release named this pool in a router rule.
fn lead_to(app: &crate::app::App, id: &str) {
    let outputs: Vec<Value> = ["std", "eco"].map(|id| ProxiesConfig::pool_output(&pool_named(app, id))).into();
    let router = json!({"id": "router:default", "name": "Default", "outputs": outputs, "rules": {"default": format!("cb:{id}")}});
    put_down(app.proxies.path(), &json!({"routes": [], "routers": [router], "entry": {"port": 23999}}));
}

#[test]
fn only_the_first_report_fills_an_old_row_and_keeps_the_original_file() {
    let folder = TestFolder::new("old-row-names");
    let app = two_pools(&folder);
    let mut old = held(&app);
    Coerce::take(&mut old["pools"][0]["steps"][0], "outputName");
    put_down(&app.paths.cloud_providers_file, &old);
    let before = look(&app);
    let report = || MachineRows::of(&app).heard(&serving("one"), &serving("one"), &[serving("one")]).unwrap();
    report();
    let after = look(&app);
    assert_eq!(pool_named(&app, "std")["steps"][0]["outputName"], "one");
    assert_eq!(after.0.len(), before.0.len() + 1);
    assert!(
        after.0.iter().any(|(name, bytes)| name.contains(".bak-machine-rows-") && bytes == &before.0["cloud-providers.json"])
    );
    report();
    assert_eq!(look(&app), after);
}

#[test]
fn an_edit_that_changes_nothing_writes_nothing_and_a_report_with_nothing_new_keeps_no_copy() {
    let folder = TestFolder::new("pools-nothing-to-write");
    let app = two_pools(&folder);
    let desk = PoolDesk::of(&app);
    let two = json!("two");
    let every_edit = |served: &str| {
        let steps = json!([{"id": "r1"}, {"id": "r2"}, {"id": "r3"}]);
        desk.save_pool(&json!({"id": "std", "name": "Std", "steps": steps, "contextAuto": true}), None).unwrap();
        desk.order(Some(&json!(["std", "eco"])), None).unwrap();
        desk.arrange().unwrap();
        desk.set_level("sub", Some(&two), Some(&json!(18000)), Some(&json!(40)), "switch").unwrap();
        desk.set_jobs("key", Some(&two), Some(&json!(["llm"]))).unwrap();
        desk.add_model("key", Some(&two)).unwrap();
        desk.set_reader(&json!({"reader": null})).unwrap();
        MachineRows::of(&app).heard(&serving("one"), &serving(served), &[serving(served)]).unwrap();
    };
    every_edit("one");
    // The file as another hand laid it out: what is compared is what it says, not how it is written.
    put_down(&app.paths.cloud_providers_file, &held(&app));
    let before = look(&app);
    every_edit("one");
    let after = look(&app);
    assert_eq!(after.1, before.1, "the file is not replaced");
    assert!(after.0 == before.0, "no byte written and no copy kept: {:?}", after.0.keys().collect::<Vec<_>>());
    every_edit("another");
    let moved = look(&app);
    assert_ne!(moved.1, before.1, "negative: a report that renames a model is written");
    let copy = moved.0.iter().find(|(name, _)| name.contains(".bak-machine-rows-")).map(|(_, held)| held);
    assert!(copy == before.0.get("cloud-providers.json"), "negative: and the file is kept beside it as it was");
}

/// What a person meets on Routing is said in the page's language: the refusal names the key of its words and what stands in them.
#[test]
fn a_refusal_met_on_routing_names_the_key_of_its_words() {
    let folder = TestFolder::new("pools-refused-words");
    let app = two_pools(&folder);
    let desk = PoolDesk::of(&app);
    let said = |refused: AppError| {
        let answer = refused.answer();
        (answer["key"].clone(), answer["params"].clone())
    };
    let taken = desk.save_pool(&json!({"id": "std", "name": "Eco"}), None).unwrap_err();
    assert_eq!(said(taken), (json!("poolNameTaken"), json!({"name": "Eco"})));
    let cabled = desk.remove_model("key", Some(&json!("two"))).unwrap_err();
    assert_eq!(said(cabled), (json!("poolModelCabled"), json!({"model": "two", "pools": "Std"})));
    let carried = desk.order(Some(&json!(["std"])), None).unwrap_err();
    assert_eq!(said(carried), (json!("staleCopyNotSaved"), json!({})));
    // A box left empty is the pool's own reckoning, and one the page does not name stays as it was: only a window that is no size is refused.
    let window = |typed: Value| desk.save_pool(&json!({"id": "eco", "contextLength": typed}), None);
    for typed in [json!(-1), json!(0), json!("0"), json!("many")] {
        let refused = window(typed.clone()).unwrap_err();
        assert_eq!((refused.status, said(refused)), (400, (json!("poolWindowBad"), json!({}))), "{typed}");
    }
    for typed in [json!(8192), json!(""), Value::Null] {
        window(typed.clone()).unwrap_or_else(|refused| panic!("{typed}: {}", refused.message));
    }
    desk.save_pool(&json!({"id": "eco", "name": "Eco 2"}), None).unwrap();
    // The move's window deletes the ticked twins one by one: another tab may have deleted one of them before.
    desk.delete("eco").unwrap();
    for (id, refused) in [("eco", desk.delete("eco")), ("never", desk.remove_step("never", "r1", None))] {
        let refused = refused.unwrap_err();
        assert_eq!((refused.status, refused.message.clone()), (404, format!("unknown pool: {id}")), "a script goes by the words");
        assert_eq!(said(refused), (json!("poolGone"), json!({})), "{id}");
    }
}

#[test]
fn a_refused_edit_leaves_both_files_to_the_byte() {
    let folder = TestFolder::new("pools-refused");
    let app = two_pools(&folder);
    lead_to(&app, "eco");
    let desk = PoolDesk::of(&app);
    let new_model = json!({"accountId": "key", "model": "never-added"});
    let pool = |said: Value| desk.save_pool(&said, None);
    let refusals: [Refused<'_>; 6] = [
        ("a pool named Eco exists", &|| pool(json!({"id": "std", "name": "Eco"}))),
        // The row's new model is put into Routing's column before the window is looked at.
        ("contextLength must be", &|| {
            pool(json!({"id": "eco", "steps": [{"id": "r1", "model": "never-added"}], "contextLength": -1}))
        }),
        ("a pool named Std exists", &|| desk.create(Some(&json!("Std")), None, None, None, Some(&new_model))),
        ("pool std has no row r9", &|| desk.connect_row("std", "r9", Some(&new_model), None, None)),
        ("pool std has no step r9", &|| desk.remove_step("std", "r9", None)),
        ("the pools changed", &|| desk.order(Some(&json!(["std"])), None).map(|ids| json!(ids))),
    ];
    let files = || (look(&app), std::fs::read(app.proxies.path()).unwrap());
    let before = files();
    for (words, edit) in refusals {
        let refusal = edit().unwrap_err();
        assert!(refusal.message.contains(words), "{words}: {}", refusal.message);
        assert!(files() == before, "{words}: a refusal wrote something");
    }
    let done = desk.delete("eco").unwrap();
    assert_eq!(done, json!({"deleted":"eco", "unclosed":0}));
    let left = files();
    assert!(left.0.0 != before.0.0 && left.1 != before.1, "negative: and both files say so");
}

#[test]
fn a_deleted_pool_leaves_the_clients_deny_lists_and_the_other_pool_stays() {
    let folder = TestFolder::new("pools-deny");
    let app = two_pools(&folder);
    lead_to(&app, "eco");
    let clients = crate::cloud::consumers::ConsumerDesk::of(&app);
    for (name, deny) in [("Blue", json!(["pool:eco", "pool:std"])), ("Grey", json!(["pool:eco"]))] {
        let client = clients.create(Some(&json!(name)), "").unwrap();
        clients.set_deny(client["routeId"].as_str().unwrap(), Some(&deny)).unwrap();
    }
    let desk = PoolDesk::of(&app);
    let done = desk.delete("eco").unwrap();
    let stored = desk.proxies().load().unwrap();
    assert_eq!(stored["routes"][0]["deny"], json!(["pool:std"]));
    assert_eq!(stored["routes"][1]["deny"], json!([]));
    assert_eq!(done["unclosed"], 2);
}

#[test]
fn no_edit_waits_for_the_proxy_s_start_after_a_delete() {
    let folder = TestFolder::new("pools-delete-and-start");
    let app = two_pools(&folder);
    let (tell, heard) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        // While it is held no proxy starts: a delete that asked for the proxy waits there, as it would for a slow start.
        Services::of(&app).held_for_hand_over(|_, _| {
            scope.spawn(|| PoolDesk::of(&app).delete("eco").unwrap());
            scope.spawn(|| {
                let start = Instant::now();
                while PoolDesk::ids_of(&CloudData::of(&app).load()).contains("eco") && start.elapsed() < Duration::from_secs(20) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                PoolDesk::of(&app).save_pool(&json!({"id": "std", "name": "Std 2"}), None).unwrap();
                tell.send(()).unwrap();
            });
            heard.recv_timeout(Duration::from_secs(10)).expect("another edit waited for the proxy's start");
        });
    });
    assert_eq!(pool_named(&app, "std")["name"], json!("Std 2"));
}

#[test]
fn two_pools_with_old_rules_can_be_deleted_together() {
    let folder = TestFolder::new("pools-two-deletes");
    let app = two_pools(&folder);
    lead_to(&app, "eco");
    std::thread::scope(|scope| {
        for id in ["std", "eco"] {
            scope.spawn(|| PoolDesk::of(&app).delete(id).unwrap());
        }
    });
    assert!(PoolDesk::ids_of(&CloudData::of(&app).load()).is_empty());
}

// What a page was shown (issue #762): a save made from an older pool or order than the stored one is refused, and says so.

/// The version of pool `id` as the board says it.
fn shown(app: &crate::app::App, id: &str) -> Value {
    let pools = PoolDesk::of(app).state().unwrap();
    let pool = pools.as_array().unwrap().iter().find(|pool| pool["id"] == json!(id)).unwrap();
    pool["revision"].clone()
}

#[test]
fn an_edit_made_from_an_older_pool_is_refused_and_writes_nothing_and_one_made_again_from_the_current_passes() {
    let folder = TestFolder::new("pools-stale");
    let app = two_pools(&folder);
    let desk = PoolDesk::of(&app);
    let (four, sorted) = (json!({"accountId": "key", "model": "four"}), json!([{"id": "r3"}, {"id": "r1"}, {"id": "r2"}]));
    let edits: [Edit<'_>; 4] = [
        ("the name", &|seen| desk.save_pool(&json!({"id": "std", "name": "Std 2"}), Some(seen))),
        ("the rows' order", &|seen| desk.save_pool(&json!({"id": "std", "steps": sorted}), Some(seen))),
        ("a cable", &|seen| desk.connect_row("std", "r2", Some(&four), None, Some(seen))),
        ("a row removed", &|seen| desk.remove_step("std", "r3", Some(seen))),
    ];
    let others: [(&str, &dyn Fn()); 2] = [
        ("another window's edit", &|| {
            let window = pool_named(&app, "std")["contextLength"].as_i64().unwrap_or(8192) + 1;
            desk.save_pool(&json!({"id": "std", "contextLength": window}), None).unwrap();
        }),
        ("a machine's report", &|| {
            let (was, now) = (["one", "another"], ["another", "one"]);
            let names =
                if pool_named(&app, "std").to_string().contains(&MachineOutputs::output_id("alpha", "one")) { was } else { now };
            let hosts = [serving(names[1])];
            assert_eq!(MachineRows::of(&app).heard(&serving(names[0]), &hosts[0], &hosts).unwrap().len(), 1);
        }),
    ];
    for (what, edit) in edits {
        for (whose, other) in others {
            let seen = shown(&app, "std");
            assert_eq!(seen.as_str().map(str::len), Some(16), "the board says the version of a pool: {seen}");
            other();
            let before = look(&app);
            let refusal = edit(&seen).unwrap_err();
            assert!(StaleCopy::is(&refusal), "{what} after {whose}: {refusal:?}");
            assert!(
                refusal.message.starts_with("the rows and settings of the pool Std"),
                "it names the pool: {}",
                refusal.message
            );
            assert!(look(&app) == before, "{what} after {whose}: a refusal writes nothing");
        }
        edit(&shown(&app, "std")).unwrap_or_else(|refusal| panic!("{what}, from the current version: {}", refusal.message));
    }
    // Negative: what stands outside the pool's own rows and settings does not make its copy old.
    let seen = shown(&app, "std");
    desk.save_pool(&json!({"id": "eco", "name": "Eco 2"}), None).unwrap();
    desk.set_level("sub", Some(&json!("two")), Some(&json!(18000)), Some(&json!(40)), "switch").unwrap();
    desk.add_model("key", Some(&json!("ten"))).unwrap();
    desk.order(Some(&json!(["eco", "std"])), None).unwrap();
    desk.save_pool(&json!({"id": "std", "contextLength": 8192}), Some(&seen)).unwrap();
    // A script names no version: its edit is made on what the file holds.
    desk.save_pool(&json!({"id": "std", "name": "Std 3"}), None).unwrap();
    // A pool that is gone: a page takes the board without it, a script is told there is none.
    let seen = shown(&app, "eco");
    desk.delete("eco").unwrap();
    let gone = |seen: Option<&Value>| desk.save_pool(&json!({"id": "eco", "name": "Eco 3"}), seen).unwrap_err();
    assert!(StaleCopy::is(&gone(Some(&seen))));
    assert_eq!((gone(None).status, gone(None).answer()["key"].clone()), (404, json!("poolGone")));
}

#[test]
fn a_save_silent_about_a_row_is_refused_by_the_row_s_name() {
    let folder = TestFolder::new("pools-silent-row");
    let app = two_pools(&folder);
    let desk = PoolDesk::of(&app);
    desk.add_row("std", None, None, None).unwrap();
    let new_row = ids(&pool_named(&app, "std"))[3].clone();
    let silent_about = |id: &str| -> Vec<Value> {
        let all = ids(&pool_named(&app, "std"));
        all.iter().filter(|held| *held != id).map(|held| json!({"id": held})).collect()
    };
    let before = look(&app);
    for (row, cabled) in [("r1", "one"), ("r2", "two of key"), (&new_row, "no model")] {
        for seen in [None, Some(shown(&app, "std"))] {
            let refusal = desk.save_pool(&json!({"id": "std", "steps": silent_about(row)}), seen.as_ref()).unwrap_err();
            let words = format!(
                "pool.steps says nothing of the row {row} ({cabled}): a save keeps every row, and /api/pools/remove-step takes one away"
            );
            assert_eq!((refusal.status, refusal.message), (400, words));
        }
    }
    assert!(look(&app) == before, "a refusal writes nothing");
    desk.save_pool(&json!({"id": "std", "name": "Std 2"}), None).unwrap();
    assert_eq!(ids(&pool_named(&app, "std")).len(), 4, "negative: a save that says nothing of the rows at all keeps them");
    desk.remove_step("std", "r2", None).unwrap();
    assert_eq!(ids(&pool_named(&app, "std")), ["r1", "r3", &new_row], "negative: remove-step takes the row away");
}

#[test]
fn an_order_is_made_from_the_order_the_page_drew() {
    let folder = TestFolder::new("pools-stale-order");
    let app = two_pools(&folder);
    let desk = PoolDesk::of(&app);
    let order = |ids: Value, was: Option<Value>| desk.order(Some(&ids), was.as_ref());
    let stored = || held(&app)["pools"].as_array().unwrap().iter().map(|pool| Coerce::text(pool.get("id"))).collect::<Vec<_>>();
    order(json!(["eco", "std"]), Some(json!(["std", "eco"]))).unwrap();
    assert_eq!(stored(), ["eco", "std"], "from the order that stands");
    let refusal = order(json!(["std", "eco"]), Some(json!(["std", "eco"]))).unwrap_err();
    assert!(StaleCopy::is(&refusal), "another hand moved a card meanwhile: {refusal:?}");
    assert!(refusal.message.starts_with("the pools changed since"), "{}", refusal.message);
    desk.create(Some(&json!("New")), None, None, None, None).unwrap();
    let refusal = order(json!(["std", "eco"]), Some(json!(["eco", "std"]))).unwrap_err();
    assert!(StaleCopy::is(&refusal), "a pool made meanwhile: {refusal:?}");
    assert_eq!(stored(), ["eco", "std", "New"], "a refusal moves nothing");
    order(json!(["New", "std", "eco"]), None).unwrap();
    assert_eq!(stored(), ["New", "std", "eco"], "a script that names no order of before is obeyed");
    let refusal = order(json!(["std", "eco"]), None).unwrap_err();
    assert!(!StaleCopy::is(&refusal) && refusal.status == 409, "negative: a list that is not the pools is refused as before");
}

// A file of a release before #766: the hours its models were open in stand under `schedules`. Nobody reads them now, and every edit of the
// file is what it is over a file without them.

#[test]
fn an_account_is_renamed_and_deleted_over_a_file_of_before_as_over_any_other() {
    let folder = TestFolder::new("pools-file-of-before");
    let app = two_pools(&folder);
    let mut document = held(&app);
    let of_both = |said: Value| json!({"key": said, "sub": said});
    document["levels"] = of_both(json!({"two": {"stopAt": {"18000": 20}, "switchAt": {"18000": 30}}}));
    document["addedModels"] = of_both(json!(["two"]));
    document["modelJobs"] = of_both(json!({"two": ["llm"]}));
    let sub_s = json!({"id": "r2", "accountId": "sub", "model": "two", "enabled": true});
    document["pools"][1]["steps"].as_array_mut().unwrap().push(sub_s);
    put_down(&app.paths.cloud_providers_file, &document);
    let the_same_names = || {
        for (id, name) in [("std", "Std"), ("eco", "Eco")] {
            PoolDesk::of(&app).save_pool(&json!({"id": id, "name": name}), None).unwrap();
        }
    };
    // The pools as a save lays them out, so that what is compared below is what the schedules do and nothing else.
    the_same_names();
    let document = held(&app);
    let shut = json!({"enabled": true, "windows": [{"days": [], "from": "09:00", "to": "18:00"}]});
    let mut before = document.clone();
    for key in
        ["acc:key/two".to_string(), "acc:sub/two".to_string(), format!("out:{}", MachineOutputs::output_id("alpha", "one"))]
    {
        before["schedules"][key] = shut.clone();
    }
    put_down(&app.paths.cloud_providers_file, &before);
    let kept = ["pools", "levels", "addedModels", "modelJobs"];
    let said = |file: &Value| kept.map(|key| file[key].clone());

    // A save that changes nothing writes nothing: the file of before stays to the byte.
    let as_it_was = look(&app);
    the_same_names();
    assert!(look(&app) == as_it_was, "the file of before is not rewritten for its schedules' sake");

    CloudData::of(&app).upsert_account(&json!({"id": "key", "name": "Key 2"}), 1_800_000_000).unwrap();
    let renamed = held(&app);
    let names: Vec<&Value> = renamed["accounts"].as_array().unwrap().iter().map(|account| &account["name"]).collect();
    assert_eq!(names, [&json!("Sub"), &json!("Key 2")]);
    assert_eq!(said(&renamed), said(&document), "a renamed account keeps its rows and what is said of its models");
    assert_eq!(renamed.get("schedules"), None, "and the file written has no schedules");

    put_down(&app.paths.cloud_providers_file, &before);
    PoolDesk::of(&app).remove_account("key").unwrap();
    let left = held(&app);
    let ids_of = |rows: &Value| rows.as_array().unwrap().iter().map(|row| row["id"].clone()).collect::<Vec<_>>();
    assert_eq!(ids_of(&left["accounts"]), [json!("sub")]);
    assert_eq!(ids_of(&left["pools"][0]["steps"]), [json!("r1")], "its rows go from every pool, the machine's row stays");
    assert_eq!(left["pools"][1]["steps"], json!([document["pools"][1]["steps"][1]]), "and so does another account's");
    let only_sub_s = |key: &str| json!({"sub": document[key]["sub"]});
    for key in ["levels", "addedModels", "modelJobs"] {
        assert_eq!(left[key], only_sub_s(key), "{key}: what was said of its models goes, of another account's stays");
    }
    assert_eq!(left.get("schedules"), None, "and the file written has no schedules");
}
