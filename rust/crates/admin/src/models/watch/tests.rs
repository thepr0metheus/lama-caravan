//! Was anything we have re-issued: what the watcher measures, over a hub that stands in, a clock in the test's hand and a folder of the test's own.

use super::super::downloads::Downloads;
use super::super::hub::tests::{RouteCall, Row, TestHub};
use super::*;
use crate::routes::pages::PageRoutes;
use crate::tests::{HandClock, StandIn, TestApp, TestFolder};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, SystemTime};

/// A moment of 2026-08-15, before the 19th and after 2020 in any time zone.
const DAY: u64 = 1_786_795_200;
/// The clock's moment: 2026-09-08, noon or so.
const NOW: u64 = 1_788_868_800;
const NEWER: &str = "2026-08-19T00:00:00Z";
const OLDER: &str = "2020-01-01T00:00:00Z";

struct Stand {
    _folder: TestFolder,
    hub: StandIn,
    clock: Arc<HandClock>,
    app: Arc<App>,
}

impl Stand {
    fn new(name: &str, rows: Vec<Row>) -> Self {
        let folder = TestFolder::new(&format!("watch-{name}"));
        let hub = StandIn::table(rows);
        let clock = HandClock::at(NOW);
        let app = TestApp::with_clock(&folder.path, &[("CARAVAN_HUB_URL", hub.address())], clock.clone());
        Self { _folder: folder, hub, clock, app }
    }

    fn watch(&self) -> ModelWatch<'_> {
        ModelWatch::of(&self.app)
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.app.models_dir().join(rel)
    }

    /// A file of `size` bytes last written at `when`, as the walk finds it.
    fn put(&self, rel: &str, size: usize, when: u64) {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, vec![b'x'; size]).unwrap();
        let moment = SystemTime::UNIX_EPOCH + Duration::from_secs(when);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(moment).unwrap();
    }

    /// A new pass reaches the hub again.
    fn forget_the_hub(&self) {
        self.app.hub_memory.clear();
    }

    fn turned_on(&self, body: &Value) {
        self.watch().set_settings(body);
    }

    fn saved_watch(&self, doc: &Value) {
        self.app.admin.saving(|state| state.insert("modelWatch".to_string(), doc.clone()));
    }

    fn saved_report(&self, doc: &Value) {
        self.app.admin.saving(|state| state.insert("modelFreshness".to_string(), doc.clone()));
    }

    fn running(&self) -> bool {
        *self.app.watch_memory.running.lock().unwrap()
    }

    fn set_running(&self, running: bool) {
        *self.app.watch_memory.running.lock().unwrap() = running;
    }

    /// Waits for the pass a board started.
    fn pass_ended(&self) {
        for _ in 0..5000 {
            if !self.running() {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("the pass did not end");
    }

    fn downloads_ended(&self) {
        for _ in 0..5000 {
            if Downloads::of(&self.app).all().values().all(|job| job["done"] == json!(true)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("a download did not end");
    }

    /// The day the clock says, as the watcher writes it.
    fn today(&self) -> String {
        LocalTime::of(self.app.now_whole()).unwrap().date()
    }

    /// The board's page as its route answers it.
    fn board_page(&self) -> (u16, String) {
        RouteCall::page(&self.app, &PageRoutes::ROUTES, "/board")
    }

    /// The file behind the board's and the machines' pages.
    fn put_the_page(&self) {
        let page = self.app.paths.static_dir.join("index.html");
        std::fs::create_dir_all(page.parent().unwrap()).unwrap();
        std::fs::write(&page, b"the page").unwrap();
    }

    /// Waits for the day a board's page marks behind the page's back.
    fn day_marked(&self) {
        for _ in 0..5000 {
            if self.watch().settings()["lastCheckDay"] == json!(self.today()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("the day was not marked");
    }
}

/// A file of a repository's tree of this size and commit date.
fn remote(name: &str, size: i64, date: &str) -> Value {
    let mut entry = TestHub::lfs(name, size, &"b".repeat(64));
    entry["lastCommit"]["date"] = json!(date);
    entry
}

fn four_files() -> Vec<Row> {
    vec![TestHub::tree(
        "a/b",
        vec![remote("same.gguf", 100, OLDER), remote("smaller.gguf", 90, NEWER), remote("newer.gguf", 100, NEWER)],
    )]
}

/// The repository `a/b` of four files of a hundred bytes, written on `DAY`.
fn four_files_stand(name: &str) -> Stand {
    let stand = Stand::new(name, four_files());
    for file in ["same.gguf", "smaller.gguf", "newer.gguf", "only-ours.gguf"] {
        stand.put(&format!("b/a/Q4/{file}"), 100, DAY);
    }
    stand
}

fn state<'report>(report: &'report Value, key: &str) -> &'report Value {
    &report["repos"]["a/b"]["files"][key]["state"]
}

#[test]
fn a_pass_with_the_check_off_reaches_no_network_and_a_pressed_button_does() {
    let stand = Stand::new("off", vec![TestHub::tree("u/Q", Vec::new())]);
    stand.put("Q/u/Q4/a.gguf", 1, DAY);
    assert_eq!(stand.watch().check_pass(false), json!({"checked": false, "reason": "auto-check off"}));
    assert_eq!(stand.hub.targets(), Vec::<String>::new(), "the checkbox is off, and nothing knocks outward");
    assert_eq!(stand.watch().report(), json!({"checkedAt": 0, "repos": {}}), "and nothing was measured");
    let pressed = stand.watch().check_pass(true);
    assert_eq!(pressed["checked"], json!(true));
    assert_eq!(stand.hub.targets().len(), 1, "a pressed button is a direct request");
    assert_eq!(stand.watch().report()["checkedAt"], json!(NOW), "the report keeps WHEN it was measured");
    assert_eq!(stand.watch().settings()["lastCheckAt"], json!(NOW));
}

#[test]
fn a_pass_with_the_check_on_goes_by_itself() {
    let stand = Stand::new("on", vec![TestHub::tree("u/Q", Vec::new())]);
    stand.put("Q/u/Q4/a.gguf", 1, DAY);
    stand.turned_on(&json!({"check": true}));
    assert_eq!(stand.watch().check_pass(false)["checked"], json!(true));
    assert_eq!(stand.hub.targets().len(), 1);
}

#[test]
fn each_tier_turns_on_the_one_before_it_and_none_after_it() {
    let stand = Stand::new("tiers", Vec::new());
    let watch = stand.watch();
    let tiers = |settings: &Value| (settings["check"].clone(), settings["download"].clone(), settings["keepPrev"].clone());
    let (yes, no) = (json!(true), json!(false));
    assert_eq!(tiers(&watch.settings()), (no.clone(), no.clone(), no.clone()), "nothing said: every tier is off");
    assert_eq!(
        tiers(&watch.set_settings(&json!({"download": true}))),
        (yes.clone(), yes.clone(), no.clone()),
        "downloading turns checking on: or nobody would be there to do it"
    );
    assert_eq!(
        tiers(&watch.set_settings(&json!({"check": true}))),
        (yes.clone(), no.clone(), no.clone()),
        "and a check downloads nothing by itself"
    );
    assert_eq!(
        tiers(&watch.set_settings(&json!({"check": true, "keepPrev": true}))),
        (yes, no.clone(), json!(true)),
        "keeping the previous build is about room, not about the automatic"
    );
    assert_eq!(tiers(&watch.set_settings(&json!({}))), (no.clone(), no.clone(), no), "a box not sent is a box cleared");
}

#[test]
fn the_old_hour_of_the_schedule_is_no_setting_and_saving_keeps_the_day() {
    let stand = Stand::new("old-hour", Vec::new());
    stand.saved_watch(&json!({"check": true, "at": "03:00", "replace": true, "lastCheckDay": "2026-09-08"}));
    assert!(stand.watch().settings().get("at").is_none());
    let saved = stand.watch().set_settings(&json!({"check": true, "at": "25:00"}));
    assert!(saved.get("at").is_none());
    let kept = stand.app.admin.read(|doc| doc.get("modelWatch").cloned()).unwrap();
    assert!(kept.get("at").is_none() && kept.get("replace").is_none(), "wiped from the state, and no refusal: {kept}");
    assert_eq!(saved["lastCheckDay"], json!("2026-09-08"), "saving neither marks a day nor wipes it");
}

#[test]
fn a_file_is_same_size_date_or_unknown_and_each_is_counted() {
    let stand = four_files_stand("states");
    stand.watch().check_pass(true);
    let report = stand.watch().report();
    assert_eq!(state(&report, "b/a/Q4/same.gguf"), &json!("same"));
    assert_eq!(state(&report, "b/a/Q4/smaller.gguf"), &json!("size"));
    assert_eq!(state(&report, "b/a/Q4/newer.gguf"), &json!("date"));
    assert_eq!(
        state(&report, "b/a/Q4/only-ours.gguf"),
        &json!("unknown"),
        "the repository no longer lists it: not matches, and not silence"
    );
    assert_eq!(
        report["repos"]["a/b"]["summary"],
        json!({"differs": 2, "bySize": 1, "byDate": 1, "unknown": 1, "same": 1, "missing": 0})
    );
}

#[test]
fn a_rows_key_is_the_path_and_it_says_both_sizes_and_where_the_new_build_goes() {
    let stand = four_files_stand("row");
    let pass = stand.watch().check_pass(true);
    assert_eq!((&pass["repos"], &pass["unreachable"], &pass["differs"]), (&json!(1), &json!(0), &json!(2)));
    let report = stand.watch().report();
    let row = &report["repos"]["a/b"]["files"]["b/a/Q4/smaller.gguf"];
    assert_eq!((&row["localSize"], &row["remoteSize"]), (&json!(100), &json!(90)), "no second trip to the hub for it");
    assert_eq!(
        (&row["localPath"], &row["remotePath"]),
        (&json!(stand.path("b/a/Q4/smaller.gguf").to_string_lossy()), &json!("smaller.gguf"))
    );
    assert_eq!((&row["repo"], &row["name"]), (&json!("a/b"), &json!("smaller.gguf")));
    assert_eq!(row["remoteDate"], json!("2026-08-19"), "by the calendar day");
    assert_eq!(stand.watch().freshness_by_path()["b/a/Q4/smaller.gguf"], "size", "and the list of models reads the same report");
}

#[test]
fn a_refused_repository_is_said_on_every_file_as_unknown_with_the_hubs_words() {
    // Issue #278. The rows used to be `{}` here — which the API read as "no claim", and the page drew as nothing at all:
    // the ⇪ chip and «fetch new» vanished from every file of the repository, and the owner read that silence as an
    // assembly blocking the update. The refusal now travels onto each file as its own state.
    let stand = Stand::new("refused", vec![TestHub::refused("/api/models/a/b/tree/main", "404 Not Found")]);
    stand.put("b/a/Q4/m.gguf", 100, DAY);
    let pass = stand.watch().check_pass(true);
    let report = stand.watch().report();
    let row = &report["repos"]["a/b"];
    assert_eq!(row["error"], json!("HTTP Error 404: Not Found"));
    let file = &row["files"]["b/a/Q4/m.gguf"];
    assert_eq!(file["state"], json!("unknown"), "not-checked, and not silence");
    assert_eq!(file["error"], json!("HTTP Error 404: Not Found"), "the hub's own words travel to the file's row");
    assert_eq!(file["localPath"], json!(stand.path("b/a/Q4/m.gguf").to_string_lossy()));
    assert_eq!(
        row["summary"],
        json!({"differs": 0, "bySize": 0, "byDate": 0, "unknown": 1, "same": 0, "missing": 0}),
        "an unchecked file counts under unknown, the summary's own rule"
    );
    assert_eq!((&pass["unreachable"], &pass["differs"]), (&json!(1), &json!(0)), "a refusal is still not a divergence");
    assert_eq!(stand.watch().settings()["lastError"], json!("1 repo(s) unreachable"), "and it is said that not everything read");
    assert_eq!(stand.watch().freshness_by_path()["b/a/Q4/m.gguf"], "unknown", "and the list of models reads the same word");
}

#[test]
fn a_refused_repository_loses_its_row_when_the_file_leaves() {
    // The relive reads the disk afresh: a file that left between passes leaves its row too — no ghost chip over a path
    // that holds nothing.
    let stand = Stand::new("refused-gone", vec![TestHub::refused("/api/models/a/b/tree/main", "404 Not Found")]);
    stand.put("b/a/Q4/m.gguf", 100, DAY);
    stand.watch().check_pass(true);
    std::fs::remove_file(stand.path("b/a/Q4/m.gguf")).unwrap();
    stand.clock.pass(2);
    let report = stand.watch().report();
    assert_eq!(report["repos"]["a/b"]["files"], json!({}));
}

#[test]
fn a_later_pass_that_reads_everything_clears_the_error() {
    let stand = Stand::new("error-clears", vec![TestHub::tree("a/b", vec![remote("m.gguf", 100, OLDER)])]);
    stand.put("b/a/Q4/m.gguf", 100, DAY);
    stand.watch().keep(|saved| saved.insert("lastError".to_string(), json!("1 repo(s) unreachable")));
    stand.watch().check_pass(true);
    assert_eq!(stand.watch().settings()["lastError"], json!(""));
}

#[test]
fn one_name_in_two_quants_is_two_rows_each_measured_on_its_own() {
    let stand = Stand::new("duplicates", vec![TestHub::tree("A/M", vec![remote("dup.gguf", 90, NEWER)])]);
    stand.put("M/A/Q5_K_M/dup.gguf", 100, 200);
    stand.put("M/A/default/dup.gguf", 100, 100);
    let local = stand.watch().local_repos();
    let copies = &local["A/M"];
    assert_eq!(copies.keys().collect::<Vec<_>>(), ["M/A/Q5_K_M/dup.gguf", "M/A/default/dup.gguf"], "each under its own path");
    assert_eq!(
        (&copies["M/A/default/dup.gguf"]["mtime"], &copies["M/A/Q5_K_M/dup.gguf"]["mtime"]),
        (&json!(100), &json!(200)),
        "and its own time"
    );
    stand.watch().check_pass(true);
    let report = stand.watch().report();
    let row = &report["repos"]["A/M"];
    assert_eq!(
        row["files"].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["M/A/Q5_K_M/dup.gguf", "M/A/default/dup.gguf"],
        "one on the hub, two here: both are checked"
    );
    assert_eq!(row["files"]["M/A/default/dup.gguf"]["name"], json!("dup.gguf"));
    assert_eq!(
        row["files"]["M/A/default/dup.gguf"]["localPath"],
        json!(stand.path("M/A/default/dup.gguf").to_string_lossy()),
        "a row leads to its own file"
    );
    assert_eq!(row["summary"]["differs"], json!(2));
}

/// A file of a repository's tree of this size and with this sum.
fn summed(path: &str, size: i64, sum: &str) -> Value {
    let mut entry = remote(path, size, OLDER);
    entry["lfs"]["oid"] = json!(sum.repeat(64));
    entry
}

/// A repository may keep two files of one name in two folders (issue #772). The hub's file was known by its name alone, the last one listed: a
/// whole copy of the other read as an old build of it, and a pass fetched that one's bytes over the copy.
#[test]
fn a_copy_is_held_against_its_own_file_of_a_name_the_repository_has_twice() {
    let tree = vec![summed("full/unet.gguf", 300, "a"), summed("small/unet.gguf", 100, "b")];
    let rows = vec![TestHub::tree("a/b", tree), TestHub::refused("/a/b/resolve/main/", "403 Forbidden")];
    let stand = Stand::new("namesakes", rows);
    for (folder, size) in [("default", 300), ("full", 300), ("small", 90), ("aside", 70)] {
        stand.put(&format!("b/a/{folder}/unet.gguf"), size, DAY);
    }
    stand.turned_on(&json!({"download": true}));
    let pass = stand.watch().check_pass(false);
    stand.downloads_ended();
    let report = stand.watch().report();
    let said = |folder: &str| {
        let row = &report["repos"]["a/b"]["files"][format!("b/a/{folder}/unet.gguf")];
        (row["state"].clone(), row["remotePath"].clone())
    };
    assert_eq!(said("default"), (json!("same"), json!("full/unet.gguf")), "a copy from before is told by its size");
    assert_eq!(said("full"), (json!("same"), json!("full/unet.gguf")), "one in the folder of its own is that file");
    assert_eq!(said("small"), (json!("size"), json!("small/unet.gguf")), "of any size: an older build of it");
    assert_eq!(said("aside"), (json!("unknown"), json!("")), "nobody can say which of the two this one was");
    let fetched: Vec<&Value> = pass["fetched"].as_array().unwrap().iter().map(|row| &row["path"]).collect();
    assert_eq!(fetched, [&json!("b/a/small/unet.gguf")], "and nothing is fetched over a copy nobody can name");
    let asked: Vec<String> = stand.hub.targets().into_iter().filter(|target| target.contains("/resolve/main/")).collect();
    assert!(asked.iter().all(|target| target.contains("small/unet.gguf") || target.contains("config.json")), "{asked:?}");
}

/// Every file of one name landed in the folder of its quant before issue #772. A folder of the repository called by that quant was taken for the mark of
/// its own file: a whole copy of the other in it read as an old build of this one, and a pass fetched this one's bytes over it.
#[test]
fn a_copy_in_the_folder_of_its_quant_is_told_by_its_size_and_nothing_is_fetched_over_it() {
    let tree = vec![
        summed("Q4_K_M/elm-Q4_K_M.gguf", 300, "a"),
        summed("Q4_K_M-fixed/elm-Q4_K_M.gguf", 280, "b"),
        summed("yew-Q8_0.gguf", 300, "c"),
        summed("Q8_0/yew-Q8_0.gguf", 280, "d"),
        summed("Q5_K_M/ash-Q5_K_M.gguf", 300, "e"),
        summed("Q5_K_M-fixed/ash-Q5_K_M.gguf", 300, "f"),
    ];
    let rows = vec![TestHub::tree("a/b", tree), TestHub::refused("/a/b/resolve/main/", "403 Forbidden")];
    let stand = Stand::new("quant-folder", rows);
    for (rel, size) in [("Q4_K_M/elm-Q4_K_M.gguf", 280), ("Q8_0/yew-Q8_0.gguf", 300), ("Q5_K_M/ash-Q5_K_M.gguf", 300)] {
        stand.put(&format!("b/a/{rel}"), size, DAY);
    }
    stand.turned_on(&json!({"download": true}));
    let pass = stand.watch().check_pass(false);
    stand.downloads_ended();
    let report = stand.watch().report();
    let said = |rel: &str| {
        let row = &report["repos"]["a/b"]["files"][format!("b/a/{rel}")];
        (row["state"].clone(), row["remotePath"].clone())
    };
    assert_eq!(said("Q4_K_M/elm-Q4_K_M.gguf"), (json!("same"), json!("Q4_K_M-fixed/elm-Q4_K_M.gguf")), "the other file, whole");
    assert_eq!(said("Q8_0/yew-Q8_0.gguf"), (json!("same"), json!("yew-Q8_0.gguf")), "the file of the root, whole");
    assert_eq!(said("Q5_K_M/ash-Q5_K_M.gguf"), (json!("unknown"), json!("")), "of one size both: nobody can say which it is");
    assert_eq!(pass["fetched"], json!([]), "negative: nothing is fetched over a whole file");
}

#[test]
fn a_file_shallower_than_three_levels_belongs_to_no_repository() {
    let stand = Stand::new("layout", Vec::new());
    stand.put("Qwen3.8-27B-GGUF/unsloth/Q4_K_XL/m.gguf", 1, DAY);
    stand.put("loose.gguf", 1, DAY);
    stand.put("vendor/x.gguf", 1, DAY);
    stand.put("Qwen3.8-27B-GGUF/unsloth/Q4_K_XL/notes.txt", 1, DAY);
    let repos = stand.watch().local_repos();
    assert_eq!(
        repos.keys().collect::<Vec<_>>(),
        ["unsloth/Qwen3.8-27B-GGUF"],
        "<model>/<author>/<quant> is <author>/<model>, and no author is made up"
    );
    let one = &repos["unsloth/Qwen3.8-27B-GGUF"];
    assert_eq!(one.keys().collect::<Vec<_>>(), ["Qwen3.8-27B-GGUF/unsloth/Q4_K_XL/m.gguf"]);
    assert_eq!(one["Qwen3.8-27B-GGUF/unsloth/Q4_K_XL/m.gguf"]["name"], json!("m.gguf"), "the hub is asked by the name");
}

#[test]
fn a_file_replaced_reads_as_it_is_now_with_no_new_trip_and_the_time_of_the_check_stays() {
    let stand = four_files_stand("relive");
    stand.watch().check_pass(true);
    let before = stand.watch().report();
    assert_eq!(state(&before, "b/a/Q4/smaller.gguf"), &json!("size"));
    let asked = stand.hub.targets().len();
    stand.put("b/a/Q4/smaller.gguf", 90, NOW);
    stand.clock.pass(2);
    let after = stand.watch().report();
    assert_eq!(state(&after, "b/a/Q4/smaller.gguf"), &json!("same"), "the file is what the hub has now: the button goes at once");
    assert_eq!(after["repos"]["a/b"]["files"]["b/a/Q4/smaller.gguf"]["localSize"], json!(90));
    assert_eq!(stand.hub.targets().len(), asked, "no trip to the hub");
    assert_eq!(after["checkedAt"], before["checkedAt"], "the time of the check is about the trip");
    assert_eq!(state(&after, "b/a/Q4/newer.gguf"), &json!("date"), "and the file beside it keeps its verdict");
}

#[test]
fn a_file_gone_from_the_disk_leaves_the_report() {
    let stand = four_files_stand("gone");
    stand.watch().check_pass(true);
    std::fs::remove_file(stand.path("b/a/Q4/only-ours.gguf")).unwrap();
    stand.clock.pass(2);
    let report = stand.watch().report();
    assert!(report["repos"]["a/b"]["files"].get("b/a/Q4/only-ours.gguf").is_none());
    assert_eq!(state(&report, "b/a/Q4/same.gguf"), &json!("same"));
}

#[test]
fn a_report_is_kept_for_a_second_unless_it_was_written_again() {
    let stand = four_files_stand("kept");
    stand.watch().check_pass(true);
    stand.watch().report();
    std::fs::remove_file(stand.path("b/a/Q4/only-ours.gguf")).unwrap();
    assert_eq!(
        state(&stand.watch().report(), "b/a/Q4/only-ours.gguf"),
        &json!("unknown"),
        "within the second: fifty readers, one look at the disk"
    );
    stand.watch().check_pass(true);
    assert!(
        stand.watch().report()["repos"]["a/b"]["files"].get("b/a/Q4/only-ours.gguf").is_none(),
        "a new report is read anew, in the same second too"
    );
}

#[test]
fn no_report_reads_as_not_checked_and_an_old_keyed_report_too() {
    let stand = Stand::new("old-report", Vec::new());
    let unchecked = json!({"checkedAt": 0, "repos": {}});
    assert_eq!(stand.watch().report(), unchecked, "not checked: time zero");
    let old = json!({"checkedAt": 9, "repos": {"a/b": {"files": {"smaller.gguf": {"state": "size", "localPath": "/m/a/b/smaller.gguf"}}}}});
    stand.saved_report(&old);
    assert_eq!(
        stand.watch().report(),
        unchecked,
        "a report keyed by name measured the wrong file: its verdicts are not carried forward"
    );
    assert_eq!(stand.watch().freshness_by_path(), BTreeMap::new());
    stand.saved_report(&json!({"checkedAt": 9, "keys": "path", "repos": {"a/b": {"files": {}}}}));
    assert_eq!(
        stand.watch().report(),
        unchecked,
        "nor those of a report of the release before: it held a whole copy against another file of its name (issue #772)"
    );
    stand.watch().check_pass(true);
    assert_eq!(stand.watch().report()["checkedAt"], json!(NOW), "a pass of this release reads as its own");
}

#[test]
fn with_the_download_tier_off_a_pass_fetches_nothing() {
    let stand = four_files_stand("no-fetch");
    stand.turned_on(&json!({"check": true}));
    let pass = stand.watch().check_pass(false);
    assert_eq!(pass["fetched"], json!([]));
    assert!(
        stand.hub.targets().iter().all(|target| !target.contains("/resolve/main/") || target.contains("config.json")),
        "{:?}",
        stand.hub.targets()
    );
    assert_eq!(Downloads::of(&stand.app).all().len(), 0);
}

#[test]
fn with_the_download_tier_on_a_pass_takes_up_what_diverged_by_its_path_and_leaves_the_rest() {
    let mut rows = four_files();
    // The hub's wall: a job that started ends at its first request, and this test leaves nothing running behind it.
    rows.push(TestHub::refused("/a/b/resolve/main/", "403 Forbidden"));
    let stand = Stand::new("fetch", rows);
    for file in ["same.gguf", "smaller.gguf", "newer.gguf", "only-ours.gguf"] {
        stand.put(&format!("b/a/Q4/{file}"), 100, DAY);
    }
    stand.turned_on(&json!({"download": true}));
    let pass = stand.watch().check_pass(false);
    stand.downloads_ended();
    let fetched = pass["fetched"].as_array().unwrap();
    let paths: Vec<&Value> = fetched.iter().map(|row| &row["path"]).collect();
    assert_eq!(paths, [&json!("b/a/Q4/newer.gguf"), &json!("b/a/Q4/smaller.gguf")], "exactly what diverged; the walk's order");
    assert!(
        fetched
            .iter()
            .all(|row| row["result"] == json!("fetching") || Coerce::text(row.get("result")).contains("not enough room")),
        "{fetched:?}"
    );
    assert_eq!(stand.watch().settings()["lastFetched"], pass["fetched"], "and the models page reads what it took up");
}

#[test]
fn a_file_that_cannot_be_fetched_keeps_its_reason_and_does_not_stop_the_rest() {
    let huge = 1_i64 << 60;
    let stand =
        Stand::new("no-room", vec![TestHub::tree("a/b", vec![remote("one.gguf", huge, NEWER), remote("two.gguf", huge, NEWER)])]);
    stand.put("b/a/Q4/one.gguf", 100, DAY);
    stand.put("b/a/Q4/two.gguf", 100, DAY);
    stand.turned_on(&json!({"download": true}));
    let pass = stand.watch().check_pass(false);
    let fetched = pass["fetched"].as_array().unwrap();
    assert_eq!(fetched.len(), 2, "no room for one is said, and the other is still tried: {fetched:?}");
    assert!(fetched.iter().all(|row| Coerce::text(row.get("result")).contains("not enough room")), "{fetched:?}");
}

#[test]
fn a_board_with_the_check_off_starts_nothing_and_reaches_nothing() {
    let stand = Stand::new("board-off", vec![TestHub::tree("a/b", Vec::new())]);
    stand.put("b/a/Q4/x.gguf", 1, DAY);
    stand.saved_watch(&json!({"check": false}));
    assert_eq!(stand.watch().board_opened(), json!({"started": false, "reason": "auto-check off"}));
    assert_eq!(stand.hub.targets(), Vec::<String>::new());
    assert_eq!(stand.watch().settings()["lastCheckDay"], json!(""), "and no day is marked");
}

#[test]
fn the_first_board_of_a_day_starts_the_days_pass_with_the_day_marked_before_it() {
    let stand = Stand::new("board-first", vec![TestHub::tree("a/b", Vec::new())]);
    stand.put("b/a/Q4/x.gguf", 1, DAY);
    stand.saved_watch(&json!({"check": true, "lastCheckDay": "2026-09-07"}));
    assert_eq!(stand.watch().board_opened(), json!({"started": true, "reason": ""}));
    assert_eq!(
        stand.watch().settings()["lastCheckDay"],
        json!(stand.today()),
        "marked already, whatever the pass has done by now"
    );
    stand.pass_ended();
    assert_eq!(stand.hub.targets().len(), 1, "the pass that started is the check: it went to the hub for the repository");
    assert_eq!(stand.watch().report()["checkedAt"], json!(NOW));
}

#[test]
fn a_second_board_of_the_day_starts_no_second_pass() {
    let stand = Stand::new("board-second", vec![TestHub::tree("a/b", Vec::new())]);
    stand.put("b/a/Q4/x.gguf", 1, DAY);
    stand.saved_watch(&json!({"check": true, "lastCheckDay": stand.today()}));
    assert_eq!(stand.watch().board_opened(), json!({"started": false, "reason": "already checked today"}));
    assert_eq!(stand.hub.targets(), Vec::<String>::new());
}

#[test]
fn a_pass_that_still_runs_keeps_the_next_days_board_from_starting_another_beside_it() {
    let stand = Stand::new("board-running", vec![TestHub::tree("a/b", Vec::new())]);
    stand.put("b/a/Q4/x.gguf", 1, DAY);
    stand.saved_watch(&json!({"check": true, "lastCheckDay": "2026-09-07"}));
    stand.set_running(true);
    assert_eq!(stand.watch().board_opened(), json!({"started": false, "reason": "a pass is running"}));
    assert_eq!(stand.watch().settings()["lastCheckDay"], json!("2026-09-07"), "no day is marked for a pass that did not start");
    stand.set_running(false);
    assert_eq!(
        stand.watch().board_opened()["started"],
        json!(true),
        "ended: the flag is down, and the next board starts its own"
    );
    stand.pass_ended();
}

#[test]
fn a_pass_that_ended_leaves_the_flag_down_for_the_next_day() {
    let stand = Stand::new("board-next-day", vec![TestHub::tree("a/b", Vec::new())]);
    stand.put("b/a/Q4/x.gguf", 1, DAY);
    stand.saved_watch(&json!({"check": true, "lastCheckDay": "2026-09-07"}));
    assert_eq!(stand.watch().board_opened()["started"], json!(true));
    stand.pass_ended();
    assert_eq!(stand.watch().board_opened(), json!({"started": false, "reason": "already checked today"}));
    stand.clock.pass(86_400);
    stand.forget_the_hub();
    assert_eq!(stand.watch().board_opened()["started"], json!(true), "the next day's first board");
    stand.pass_ended();
    assert_eq!(stand.hub.targets().len(), 2);
}

#[test]
fn a_board_says_why_in_this_order_off_then_today_then_running() {
    let stand = Stand::new("board-order", Vec::new());
    let today = stand.today();
    stand.set_running(true);
    stand.saved_watch(&json!({"check": false, "lastCheckDay": today}));
    assert_eq!(stand.watch().board_opened()["reason"], json!("auto-check off"));
    stand.saved_watch(&json!({"check": true, "lastCheckDay": today}));
    assert_eq!(stand.watch().board_opened()["reason"], json!("already checked today"));
    stand.saved_watch(&json!({"check": true, "lastCheckDay": "2026-09-07"}));
    assert_eq!(stand.watch().board_opened()["reason"], json!("a pass is running"));
}

#[test]
fn the_board_page_starts_the_days_pass_and_the_machines_page_does_not() {
    let stand = Stand::new("board-page", vec![TestHub::tree("a/b", Vec::new())]);
    stand.put("b/a/Q4/x.gguf", 1, DAY);
    stand.saved_watch(&json!({"check": true, "lastCheckDay": "2026-09-07"}));
    stand.put_the_page();
    assert_eq!(RouteCall::page(&stand.app, &PageRoutes::ROUTES, "/machine"), (200, "the page".to_string()));
    assert_eq!(stand.watch().settings()["lastCheckDay"], json!("2026-09-07"), "a machine's page starts nothing");
    assert_eq!(stand.board_page(), (200, "the page".to_string()), "and the page does not wait for the pass");
    stand.day_marked();
    stand.pass_ended();
    assert_eq!(stand.hub.targets().len(), 1);
}

/// The page read the document, and a write that held it held the page too (issue #772).
#[test]
fn the_board_page_answers_while_another_write_holds_the_document() {
    let stand = Stand::new("board-busy", vec![TestHub::tree("a/b", Vec::new())]);
    stand.put("b/a/Q4/x.gguf", 1, DAY);
    stand.saved_watch(&json!({"check": true, "lastCheckDay": "2026-09-07"}));
    stand.put_the_page();
    let (said, heard) = channel();
    let answer = std::thread::scope(|scope| {
        stand.app.admin.saving(|_| {
            scope.spawn(|| drop(said.send(stand.board_page())));
            heard.recv_timeout(Duration::from_secs(10))
        })
    });
    assert_eq!(answer, Ok((200, "the page".to_string())), "the answer came with the document still held");
    stand.day_marked();
    stand.pass_ended();
    assert_eq!(stand.hub.targets().len(), 1, "and the day's pass starts once the write is over");
}

/// Two locks taken in two orders hang the controller: whoever writes the document must always find the watcher's lock free (issue #772).
#[test]
fn a_board_that_waits_for_the_document_holds_no_lock_of_the_watcher() {
    let stand = Stand::new("board-lock", Vec::new());
    stand.saved_watch(&json!({"check": true, "lastCheckDay": stand.today()}));
    let (said, heard) = channel();
    let free = std::thread::scope(|scope| {
        stand.app.admin.saving(|_| {
            scope.spawn(|| {
                said.send(()).unwrap();
                stand.watch().board_opened()
            });
            heard.recv().unwrap();
            // The board waits for the document by now; the lock is looked at for as long as a slow start takes.
            (0..100).all(|_| {
                std::thread::sleep(Duration::from_millis(2));
                stand.app.watch_memory.running.try_lock().is_ok()
            })
        })
    });
    assert!(free);
}

/// Of two boards opened at once one starts the day's pass: the day is looked at again in the write that marks it.
#[test]
fn a_board_that_looked_before_the_day_was_marked_starts_no_second_pass() {
    let stand = Stand::new("board-twice", vec![TestHub::tree("a/b", Vec::new())]);
    stand.put("b/a/Q4/x.gguf", 1, DAY);
    stand.saved_watch(&json!({"check": true, "lastCheckDay": "2026-09-07"}));
    let (said, heard) = channel();
    let second = std::thread::scope(|scope| {
        let turn = stand.app.watch_memory.running.lock().unwrap();
        let second = scope.spawn(|| {
            said.send(()).unwrap();
            stand.watch().board_opened()
        });
        heard.recv().unwrap();
        // It has read the day of before by now, and waits for its turn.
        std::thread::sleep(Duration::from_millis(100));
        stand.saved_watch(&json!({"check": true, "lastCheckDay": stand.today()}));
        drop(turn);
        second.join().unwrap()
    });
    assert_eq!(second, json!({"started": false, "reason": "already checked today"}));
    assert!(!stand.running(), "and the turn it took is given back");
    assert_eq!(stand.hub.targets(), Vec::<String>::new());
}
