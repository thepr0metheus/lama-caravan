//! A machine's model cache as the controller asks its scout, by value: what goes to the scout, what is refused first, what is kept of its answer.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::*;

#[test]
fn a_cache_with_no_keep_is_no_cache() {
    assert_eq!(ModelCacheFacts::clean(Some(&json!({"keep": 0}))), None);
    assert_eq!(ModelCacheFacts::clean(Some(&json!({}))), None);
    assert_eq!(ModelCacheFacts::clean(None), None);
}

#[test]
fn a_cache_keeps_what_it_says_in_its_shape() {
    let cleaned = ModelCacheFacts::clean(Some(&json!({
        "keep": 3, "managedBytes": 5, "budgetBytes": 0, "dir": " /a ",
        "foreign": {"files": 1, "bytes": 2, "folders": [{"folder": "x", "files": 1, "bytes": 2}, {"folder": "", "files": 1, "bytes": 2}]},
        "disk": {"totalBytes": 10, "freeBytes": 0},
    })))
    .unwrap();
    assert_eq!(cleaned["budgetBytes"], Value::Null);
    assert_eq!(cleaned["dir"], "/a");
    assert_eq!(cleaned["foreign"]["folders"], json!([{"folder": "x", "files": 1, "bytes": 2}]));
    assert_eq!(cleaned["disk"], json!({"totalBytes": 10, "freeBytes": 0}));
}

/// #164: the bound over a shelf's limit belongs to the disk the shelf lies on, and the page is to show the machine's
/// number instead of counting a second bound of its own — so the number has to reach the page, and a disk that did not
/// say one must stay unanswered rather than be given a bound nobody measured.
#[test]
fn the_bound_a_disk_gives_a_shelf_reaches_the_page_and_absence_stays_absence() {
    let with = |bound: Option<Value>| {
        let mut said =
            json!({"keep": 1, "managedBytes": 100, "budgetBytes": 600, "disk": {"totalBytes": 1000, "freeBytes": 500}});
        if let Some(bound) = bound {
            said.as_object_mut().unwrap().insert("budgetMaxBytes".to_string(), bound);
        }
        ModelCacheFacts::clean(Some(&said)).unwrap()
    };
    assert_eq!(with(Some(json!(600)))["budgetMaxBytes"], 600, "the scout's number travels to the page");
    assert_eq!(with(None).get("budgetMaxBytes"), None, "a scout that does not say a bound is not answered for");
    assert_eq!(with(Some(Value::Null)).get("budgetMaxBytes"), None, "a disk that will not say a number names no bound");
    assert_eq!(with(Some(json!("later"))).get("budgetMaxBytes"), None, "and what is no number is no bound");
}

#[test]
fn the_copies_a_machine_names_survive_the_cleaning() {
    // Issue #170: the board offers or withholds a start by what the machine says it holds, so the names travel through the controller's cleaning whole, and
    // the flag that says the list is not all of it travels with them: a name missing from a list that was cut short must not read as an absence. One shape
    // either way — `{files, more?}` — so the page never reads a key's absence as a second kind of answer.
    let clean = |raw: Value, more: Option<Value>| {
        let mut said = json!({ "keep": 1, "copies": raw });
        if let Some(more) = more {
            said.as_object_mut().unwrap().insert("copiesMore".to_string(), more);
        }
        ModelCacheFacts::clean(Some(&said)).unwrap().get("copies").cloned()
    };
    assert_eq!(clean(json!(["a/b.gguf", " c/d ", "", 5, {"x": 1}]), None), Some(json!({"files": ["a/b.gguf", "c/d"]})));
    assert_eq!(clean(json!([]), None), Some(json!({"files": []})));
    assert_eq!(clean(json!(["a/b.gguf"]), Some(json!(true))), Some(json!({"files": ["a/b.gguf"], "more": true})));
    assert_eq!(clean(json!(["a/b.gguf"]), Some(json!(false))), Some(json!({"files": ["a/b.gguf"]})));
    // A name is a path inside the library, not a length the record must survive: 600 characters are cut to 500.
    let long = "x.gguf".repeat(100);
    assert_eq!(
        clean(json!([long.chars().take(600).collect::<String>()]), None),
        Some(json!({"files": [long.chars().take(500).collect::<String>()]}))
    );
    // A scout that says nothing about its copies is not answered for: no key, and the board keeps the verdict it had.
    assert_eq!(ModelCacheFacts::clean(Some(&json!({ "keep": 1, "copiesMore": true }))).unwrap().get("copies"), None);
    assert_eq!(clean(Value::Null, None), None);
    assert_eq!(clean(json!("not a list"), None), None);
}

/// A machine's scout that answers by path and remembers, whole, what it was asked: (method, path, body).
struct StandInScout {
    address: String,
    asked: std::sync::Arc<std::sync::Mutex<Vec<(String, String, String)>>>,
}

impl StandInScout {
    fn answering(table: Vec<(&'static str, String)>) -> Self {
        use std::io::{BufRead, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = std::sync::Arc::clone(&asked);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                let (mut first, mut length) = (String::new(), 0_usize);
                reader.read_line(&mut first).unwrap();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    if let Some(said) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = said.trim().parse().unwrap();
                    }
                }
                let mut body = vec![0_u8; length];
                reader.read_exact(&mut body).unwrap();
                let mut words = first.split_whitespace();
                let (method, path) = (words.next().unwrap().to_string(), words.next().unwrap().to_string());
                if path == "/api/pairing" {
                    let mut stream = stream;
                    stream.write_all(ok_with(&json!({"hostId":"box"})).as_bytes()).unwrap();
                    continue;
                }
                let answer = table
                    .iter()
                    .find(|row| row.0 == path)
                    .map_or_else(|| "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_string(), |row| row.1.clone());
                kept.lock().unwrap().push((method, path, String::from_utf8_lossy(&body).into_owned()));
                let mut stream = stream;
                stream.write_all(answer.as_bytes()).unwrap();
            }
        });
        Self { address, asked }
    }

    fn calls(&self) -> Vec<(String, String, Value)> {
        let read = |body: &str| serde_json::from_str(body).unwrap_or(Value::Null);
        self.asked.lock().unwrap().iter().map(|(method, path, body)| (method.clone(), path.clone(), read(body))).collect()
    }
}

fn ok_with(body: &Value) -> String {
    let text = body.to_string();
    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())
}

fn refused_with(status: &str, words: &str) -> String {
    let text = json!({"error": words}).to_string();
    format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())
}

const KEEP: &str = "/api/llama-node/cache/keep";
const DELETE: &str = "/api/llama-node/cache/delete-foreign";
const BUDGET: &str = "/api/llama-node/cache/budget";
const MOVE: &str = "/api/llama-node/cache/dir";
const CLEAR: &str = "/api/llama-node/purge-cache";
const FIGURES: &str = "/api/llama-node/cache";

fn figures(keep: i64) -> Value {
    json!({"ok": true, "keep": keep, "managedBytes": 7, "foreign": {"files": 0, "bytes": 0, "folders": []}, "disk": {"totalBytes": 10, "freeBytes": 5}})
}

/// A controller with the machine `box`, its scout answering by this table, and the record it left.
fn machine(name: &str, table: Vec<(&'static str, String)>) -> (crate::tests::TestFolder, std::sync::Arc<App>, StandInScout) {
    seeded(name, table, json!({"keep": 1, "managedBytes": 5, "foreign": null, "disk": null}))
}

/// The same machine, keeping an SSD cache: the work copies a library deletion takes live there (issue #2).
fn work_machine(name: &str, table: Vec<(&'static str, String)>) -> (crate::tests::TestFolder, std::sync::Arc<App>, StandInScout) {
    seeded(name, table, json!({"keep": 1, "work": {"dir": "/mnt/nvme/ssd-cache", "chosen": true}}))
}

fn seeded(
    name: &str,
    table: Vec<(&'static str, String)>,
    cache: Value,
) -> (crate::tests::TestFolder, std::sync::Arc<App>, StandInScout) {
    let scout = StandInScout::answering(table);
    let folder = crate::tests::TestFolder::new(&format!("cache-{name}"));
    let app = crate::tests::TestApp::over(&folder.path, &[]);
    let address = scout.address.clone();
    app.admin.saving(|doc| {
        doc.insert("topology".to_string(), json!({"hosts": {"box": {"id": "box", "agentUrl": address, "modelCache": cache}}}));
    });
    (folder, app, scout)
}

fn record_of(app: &App) -> Value {
    app.admin.change(|doc| Topology::of(doc).hosts().get("box").and_then(|host| host.get("modelCache")).cloned()).unwrap()
}

#[test]
fn what_cannot_be_a_setting_is_refused_before_the_scout_is_asked() {
    let (_folder, app, scout) = machine("bad", Vec::new());
    let cache = ModelCache::of(&app);
    let bad =
        |said: Result<Value, AppError>, what: &str| assert_eq!(said.err().map(|refused| refused.status), Some(400), "{what}");
    for value in [json!("3"), json!(true), Value::Null, json!(2.5), json!([3]), json!({})] {
        bad(cache.keep("box", Some(&value)), &format!("keep {value}"));
    }
    for value in [json!("100"), json!(true), Value::Null, json!(1.5), json!([1])] {
        bad(cache.delete_foreign("box", Some(&value)), &format!("delete {value}"));
    }
    bad(cache.delete_foreign("box", None), "delete with no size");
    for value in [json!("50"), json!(2.5), json!(true), json!([]), json!({})] {
        bad(cache.budget("box", Some(&value)), &format!("budget {value}"));
    }
    for how in [json!("moov"), json!(1), json!(true)] {
        bad(cache.move_to("box", Some(&json!("/mnt/hdd")), Some(&how)), &format!("move how {how}"));
        bad(cache.work("box", Some(&json!("/mnt/hdd")), Some(&how)), &format!("work how {how}"));
    }
    for value in [json!("true"), json!(1), Value::Null] {
        bad(cache.off("box", Some(&value), None, None), &format!("off {value}"));
    }
    assert_eq!(scout.calls(), [], "the scout is not asked to delete without the size it was shown");
}

/// What the scout is asked with when the cache goes off or on: the ways an operator has, and nothing beyond them.
#[test]
fn the_cache_off_is_asked_the_way_it_was_told() {
    const OFF: &str = "/api/llama-node/cache/off";
    let (_folder, app, scout) = machine("off-asked", vec![(OFF, ok_with(&json!({"ok": true}))), (FIGURES, ok_with(&figures(1)))]);
    let cache = ModelCache::of(&app);
    let asked = |off: bool, library: Option<&Value>, from_folder: Option<bool>| {
        cache.off("box", Some(&json!(off)), library, from_folder).unwrap();
        scout.calls().into_iter().filter(|(_, path, _)| path == OFF).map(|(_, _, body)| body).next_back().unwrap()
    };
    assert_eq!(asked(true, None, None), json!({"off": true, "library": ""}), "off, and read through the controller");
    assert_eq!(
        asked(true, Some(&json!(" /mnt/lib ")), None),
        json!({"off": true, "library": "/mnt/lib"}),
        "off, and read from this folder"
    );
    // The third way (#245) is the only one that says `fromFolder`: every body the board and the controller said before stays as it was, and so do the kept answers.
    assert_eq!(
        asked(true, None, Some(true)),
        json!({"off": true, "library": "", "fromFolder": true}),
        "off, and read from the machine's folder, whose place here is not known"
    );
    assert_eq!(asked(false, Some(&json!("/mnt/lib")), None), json!({"off": false, "library": "/mnt/lib"}), "and back on");
}

#[test]
fn a_machine_nobody_reported_is_refused_and_nothing_is_sent() {
    let (_folder, app, scout) = machine("ghost", Vec::new());
    let cache = ModelCache::of(&app);
    assert_eq!(cache.keep("ghost", Some(&json!(3))).err().map(|refused| refused.status), Some(404));
    assert_eq!(cache.delete_foreign("ghost", Some(&json!(3))).err().map(|refused| refused.status), Some(404));
    assert!(cache.keep("", Some(&json!(3))).is_err(), "no machine named is no machine");
    assert_eq!(scout.calls(), []);
}

#[test]
fn the_setting_goes_to_the_scout_and_the_figures_are_asked_after_it_and_stored() {
    let trimmed = json!({"ok": true, "keep": 3, "removed": 2, "freedBytes": 30, "waiting": false});
    let (_folder, app, scout) = machine("keep", vec![(KEEP, ok_with(&trimmed)), (FIGURES, ok_with(&figures(3)))]);
    let got = ModelCache::of(&app).keep(" box ", Some(&json!(3))).unwrap();
    assert_eq!(
        scout.calls(),
        [("POST".to_string(), KEEP.to_string(), json!({"keep": 3})), ("GET".to_string(), FIGURES.to_string(), Value::Null)]
    );
    let cleaned = ModelCacheFacts::clean(Some(&figures(3))).unwrap();
    assert_eq!(got, json!({"ok": true, "hostId": "box", "result": trimmed, "modelCache": cleaned}));
    assert_eq!(record_of(&app), cleaned, "a board read a moment later shows them");
}

#[test]
fn a_scout_that_did_not_do_it_is_not_said_to_have_done_it() {
    let (_folder, app, _scout) =
        machine("no", vec![(KEEP, ok_with(&json!({"ok": false, "error": "refused"}))), (FIGURES, ok_with(&figures(1)))]);
    assert_eq!(ModelCache::of(&app).keep("box", Some(&json!(2))).unwrap()["ok"], json!(false));
}

#[test]
fn figures_that_cannot_be_asked_or_read_leave_the_record_as_the_last_report_left_it() {
    for (name, answer) in
        [("quiet", refused_with("500 Oops", "box unreachable")), ("garbage", ok_with(&json!({"ok": true, "keep": 0})))]
    {
        let (_folder, app, _scout) = machine(name, vec![(KEEP, ok_with(&json!({"ok": true}))), (FIGURES, answer)]);
        let before = record_of(&app);
        let got = ModelCache::of(&app).keep("box", Some(&json!(3))).unwrap();
        assert_eq!((&got["ok"], &got["modelCache"]), (&json!(true), &Value::Null), "{name}: set, and no figures known");
        assert_eq!(record_of(&app), before, "{name}");
    }
}

#[test]
fn a_deletion_goes_with_the_size_the_operator_was_shown_and_nothing_else() {
    let (_folder, app, scout) = machine(
        "delete",
        vec![(DELETE, ok_with(&json!({"ok": true, "removed": 3, "freedBytes": 67}))), (FIGURES, ok_with(&figures(1)))],
    );
    let got = ModelCache::of(&app).delete_foreign("box", Some(&json!(67))).unwrap();
    assert_eq!(scout.calls()[0], ("POST".to_string(), DELETE.to_string(), json!({"expectBytes": 67})));
    assert_eq!(got["result"]["removed"], json!(3));
    let (_folder, app, scout) =
        machine("delete-zero", vec![(DELETE, ok_with(&json!({"ok": true, "removed": 0}))), (FIGURES, ok_with(&figures(1)))]);
    ModelCache::of(&app).delete_foreign("box", Some(&json!(0))).unwrap();
    assert_eq!(
        scout.calls()[0].2,
        json!({"expectBytes": 0}),
        "0 is a size: nothing was shown to lie there, and the scout decides"
    );
}

#[test]
fn a_deletion_the_scout_refuses_comes_back_in_its_words_and_nothing_is_asked_or_stored_after_it() {
    let words = "the cache changed since it was shown: nothing was deleted";
    let (_folder, app, scout) =
        machine("delete-refused", vec![(DELETE, refused_with("409 Conflict", words)), (FIGURES, ok_with(&figures(1)))]);
    let before = record_of(&app);
    let refused = ModelCache::of(&app).delete_foreign("box", Some(&json!(67))).err().unwrap();
    assert_eq!(refused.status, 502);
    assert_eq!(refused.message, format!("box: {words}"));
    assert_eq!(scout.calls().len(), 1);
    assert_eq!(record_of(&app), before);
}

/// A folder that is not left for the last copies of models in it is no failure of the machine: the page names them in its own language, and the files can go along.
#[test]
fn a_folder_that_keeps_copies_is_refused_by_their_names() {
    const WORK: &str = "/api/llama-node/cache/work";
    let words = "the folder stays, and nothing was deleted";
    let refusal = |key: &str| {
        let body = json!({"error": words, "key": key, "params": {"models": "x-Q4, +2"}}).to_string();
        format!("HTTP/1.1 409 Conflict\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
    };
    let left = |key: &str| {
        let (_folder, app, scout) = machine("move-keeps", vec![(MOVE, refusal(key)), (WORK, refusal(key))]);
        let (cache, before, delete) = (ModelCache::of(&app), record_of(&app), json!("delete"));
        let answers = [cache.move_to("box", None, Some(&delete)), cache.work("box", None, Some(&delete))];
        assert_eq!(scout.calls().len(), 2, "no figures are asked after a refusal");
        assert_eq!(record_of(&app), before);
        answers.map(|answer| answer.unwrap_err())
    };
    for refused in left("modelFolderKeepsCopies") {
        assert_eq!((refused.status, refused.message), (409, format!("box: {words}")));
        let said = refused.said.unwrap();
        assert_eq!((said.key, said.params["models"].as_str()), ("modelFolderKeepsCopies", "x-Q4, +2"));
    }
    for refused in left("aWordOfALaterScout") {
        assert_eq!((refused.status, refused.said), (502, None), "no page has words for that one");
    }
}

#[test]
fn the_budget_goes_in_bytes_and_null_takes_it_off() {
    let (_folder, app, scout) = machine("budget", vec![(BUDGET, ok_with(&json!({"ok": true}))), (FIGURES, ok_with(&figures(1)))]);
    let cache = ModelCache::of(&app);
    cache.budget("box", Some(&json!(50_i64 << 30))).unwrap();
    cache.budget("box", Some(&Value::Null)).unwrap();
    cache.budget("box", None).unwrap();
    let sent: Vec<Value> = scout.calls().into_iter().filter(|call| call.1 == BUDGET).map(|call| call.2).collect();
    assert_eq!(sent, [json!({"budgetBytes": 50_i64 << 30}), json!({"budgetBytes": null}), json!({"budgetBytes": null})]);
}

#[test]
fn a_move_and_a_clearing_go_as_they_were_said() {
    let (_folder, app, scout) = machine(
        "move",
        vec![
            (MOVE, ok_with(&json!({"ok": true, "removed": 5}))),
            (CLEAR, ok_with(&json!({"ok": true}))),
            (FIGURES, ok_with(&figures(1))),
        ],
    );
    let cache = ModelCache::of(&app);
    cache.move_to(" box ", Some(&json!(" /mnt/hdd/models ")), None).unwrap();
    cache.clear("box").unwrap();
    let sent: Vec<(String, Value)> =
        scout.calls().into_iter().filter(|call| call.1 != FIGURES).map(|call| (call.1, call.2)).collect();
    assert_eq!(
        sent,
        [(MOVE.to_string(), json!({"path": "/mnt/hdd/models", "how": "delete"})), (CLEAR.to_string(), json!({}))],
        "a board from before the choice moves as every move did then"
    );
}

#[test]
fn a_cache_block_is_kept_only_for_what_can_be_read() {
    let base = json!({"keep": 1, "managedBytes": 5, "foreign": {"files": 1, "bytes": 2, "folders": []}, "disk": {"totalBytes": 10, "freeBytes": 1}});
    let with = |key: &str, value: Value| {
        let mut doc = base.clone();
        doc[key] = value;
        doc
    };
    let clean = |doc: &Value| ModelCacheFacts::clean(Some(doc));
    for value in [json!(0), json!(-1), json!(true), json!("3"), json!(2.5), Value::Null, json!([])] {
        assert_eq!(clean(&with("keep", value.clone())), None, "keep {value}: there is no cache that keeps no model");
    }
    assert_eq!(clean(&with("keep", json!(5))).unwrap()["keep"], json!(5), "the range is the scout's to refuse");
    for not_a_block in [Value::Null, json!([]), json!("keep 1"), json!(7), json!(true)] {
        assert_eq!(clean(&not_a_block), None, "{not_a_block}: never a block of zeros");
    }
    for value in [json!(-1), json!(true), json!("12"), json!(1.5), Value::Null] {
        assert_eq!(
            clean(&with("managedBytes", value.clone())).unwrap()["managedBytes"],
            Value::Null,
            "managed {value}: unknown, not a number"
        );
    }
    for value in [json!("5"), json!(true), json!(0), json!(-1), json!(2.5)] {
        assert_eq!(clean(&with("budgetBytes", value.clone())).unwrap()["budgetBytes"], Value::Null, "budget {value}");
    }
    assert_eq!(
        clean(&base).unwrap().get("budgetBytes"),
        None,
        "a scout that says none: this scout cannot, which is not none chosen"
    );
    for value in [json!("relative/models"), json!(""), Value::Null, json!(7), json!(["/x"])] {
        assert_eq!(clean(&with("dir", value.clone())).unwrap().get("dir"), None, "dir {value}");
    }
    for value in [
        json!({"totalBytes": 0, "freeBytes": 0}),
        json!({"totalBytes": 100}),
        json!({"freeBytes": 100}),
        json!({"totalBytes": "9", "freeBytes": 1}),
        json!({"totalBytes": 100, "freeBytes": -1}),
        json!({"totalBytes": true, "freeBytes": 1}),
        json!([100, 1]),
    ] {
        assert_eq!(clean(&with("disk", value.clone())).unwrap()["disk"], Value::Null, "disk {value}");
    }
    assert_eq!(
        clean(&with("disk", json!({"totalBytes": 100, "freeBytes": 0}))).unwrap()["disk"]["freeBytes"],
        json!(0),
        "a full disk is a fact"
    );
    for key in ["files", "bytes"] {
        for value in [json!(-1), json!(true), json!("3"), Value::Null] {
            let mut foreign = base["foreign"].clone();
            foreign[key] = value.clone();
            assert_eq!(
                clean(&with("foreign", foreign)).unwrap()["foreign"],
                Value::Null,
                "foreign {key} {value}: not a clean folder"
            );
        }
    }
    assert_eq!(clean(&with("foreign", json!("none"))).unwrap()["foreign"], Value::Null);
    let rows: Vec<Value> = (0..12).map(|at| json!({"folder": format!("f{at}"), "files": 1, "bytes": 10 + at})).collect();
    let kept = clean(&with("foreign", json!({"files": 12, "bytes": 999, "folders": rows.clone()}))).unwrap();
    assert_eq!(kept["foreign"]["folders"], json!(rows[..8]), "the first 8, in the scout's order");
    let messy = json!([{"folder": "ok", "files": 1, "bytes": 5}, {"folder": "", "files": 1, "bytes": 5}, {"files": 1, "bytes": 5}, {"folder": "no-size", "files": 1}, {"folder": "negative", "files": 1, "bytes": -5}, "text", null, 7, {"folder": "x".repeat(300), "files": 2, "bytes": 8}]);
    let got = clean(&with("foreign", json!({"files": 4, "bytes": 13, "folders": messy}))).unwrap();
    assert_eq!(
        got["foreign"]["folders"],
        json!([{"folder": "ok", "files": 1, "bytes": 5}, {"folder": "x".repeat(200), "files": 2, "bytes": 8}])
    );
    assert_eq!(
        clean(&with("foreign", json!({"files": 0, "bytes": 0, "folders": "none"}))).unwrap()["foreign"]["folders"],
        json!([])
    );
}

#[test]
fn the_way_a_machine_reads_with_its_cache_off_reaches_the_board_only_as_it_is_said() {
    let base = json!({"keep": 1, "managedBytes": 5, "foreign": {"files": 1, "bytes": 2, "folders": []}, "disk": {"totalBytes": 9, "freeBytes": 3}});
    let with = |key: &str, value: Value| {
        let mut raw = base.clone();
        raw[key] = value;
        ModelCacheFacts::clean(Some(&raw)).unwrap()
    };
    assert_eq!(with("through", json!(true))["through"], true);
    assert_eq!(with("canThrough", json!(false))["canThrough"], false);
    assert!(with("through", json!("yes")).get("through").is_none(), "what is no yes or no says nothing");
    assert!(
        ModelCacheFacts::clean(Some(&base)).unwrap().get("canThrough").is_none(),
        "an older scout says nothing of it: the board offers it no way it may refuse"
    );
}

/// What a page promises before the button is pressed is true of the machine's own scout.
#[test]
fn a_scout_that_keeps_the_last_copies_says_so_and_one_of_before_is_not_answered_for() {
    let kept = |said: Value| ModelCacheFacts::clean(Some(&said)).unwrap().get("keepsLastCopies").cloned();
    assert_eq!(kept(json!({"keep": 1, "keepsLastCopies": true})), Some(json!(true)));
    assert_eq!(kept(json!({"keep": 1})), None);
}

#[test]
fn the_cells_work_folder_is_kept_only_as_a_scout_says_it_whole() {
    let said = |work: Value| ModelCacheFacts::clean(Some(&json!({"keep": 1, "work": work}))).unwrap().get("work").cloned();
    assert_eq!(
        said(json!({"dir": " /mnt/hdd/strata ", "chosen": true, "bytes": 7})),
        Some(json!({"dir": "/mnt/hdd/strata", "chosen": true, "bytes": 7}))
    );
    assert_eq!(
        said(json!({"dir": "/c", "chosen": false})),
        Some(json!({"dir": "/c", "chosen": false, "bytes": null})),
        "bytes not measured are not 0"
    );
    assert_eq!(said(json!({"dir": "relative", "chosen": true})), None, "no folder of a machine");
    assert_eq!(said(json!({"dir": "/c"})), None, "chosen or not, unsaid, is no fact");
    assert_eq!(said(json!(null)), None);
}

/// Issue #303: the shelf keeps a word of its own about the assemblies of the on-demand groups — the log of starts carries twenty starts and
/// is no place to read this from. The record carries the shelf's whole count and a page of the assemblies; the tail the page leaves out is
/// named, because a list cut short that does not say it was cut short says «these are all of them», and that is a lie about the disk.
#[test]
fn what_a_shelf_holds_for_the_groups_reaches_the_board_with_its_hidden_tail_named() {
    let said = |held: Value| {
        ModelCacheFacts::clean(Some(&json!({"keep": 1, "work": {"dir": "/nvme/work", "chosen": true, "held": held}}))).unwrap()
            ["work"]["held"]
            .clone()
    };
    let rows = |count: usize| {
        json!({"assemblies": count,
               "cells": (0..count).map(|i| json!({"cell": format!("c{i:04}"), "files": [format!("org/o{i}/m.gguf")]})).collect::<Vec<Value>>()})
    };
    assert_eq!(
        said(rows(2)),
        json!({"assemblies": 2, "cells": [{"cell": "c0000", "files": ["org/o0/m.gguf"]}, {"cell": "c0001", "files": ["org/o1/m.gguf"]}]}),
        "a page the shelf did not cut says no more"
    );
    let cut = said(rows(ModelCacheFacts::FOLDERS + 3));
    assert_eq!(cut["assemblies"], ModelCacheFacts::FOLDERS + 3, "the count is the shelf's whole word, not the page's");
    assert_eq!(cut["cells"].as_array().unwrap().len(), ModelCacheFacts::FOLDERS, "the record carries a page of the assemblies");
    assert_eq!(cut["heldMore"], true, "and names the tail the page leaves out");
    assert_eq!(said(json!({"assemblies": 0, "cells": []})), json!({"assemblies": 0, "cells": []}));
    assert_eq!(
        said(json!({})),
        json!({"assemblies": Value::Null}),
        "a shelf never asked to hold says no number: «asked, and nothing to hold» is a different answer"
    );
    assert!(
        ModelCacheFacts::clean(Some(&json!({"keep": 1, "work": {"dir": "/c", "chosen": true}}))).unwrap()["work"]
            .get("held")
            .is_none(),
        "a scout from before #303 says no word at all: the board is not handed an absence it would read as zero"
    );
}

#[test]
fn the_engine_s_own_data_folders_reach_the_board_only_as_the_scout_says_them() {
    // issue #258: the engine's own data outside the library — weighed, never touched; a gone folder is named as gone, not weighed as zero.
    let said =
        |data: Value| ModelCacheFacts::clean(Some(&json!({"keep": 1, "engineData": data}))).unwrap().get("engineData").cloned();
    assert_eq!(
        said(
            json!({"dirs": [{"dir": " /home/u/Strata-data/mtp ", "exists": true, "bytes": 848, "files": 2}, {"dir": "/home/u/Strata-data/gone", "exists": false}], "bytes": 848, "files": 2})
        ),
        Some(
            json!({"dirs": [{"dir": "/home/u/Strata-data/mtp", "exists": true, "bytes": 848, "files": 2}, {"dir": "/home/u/Strata-data/gone", "exists": false}], "bytes": 848, "files": 2})
        )
    );
    assert_eq!(said(json!({"dirs": []})), Some(json!({"dirs": []})), "nothing named: an empty list, no made-up weight");
    assert_eq!(
        said(
            json!({"dirs": [{"dir": "relative", "exists": true}, {"dir": "/ok", "exists": "yes"}, {"dir": "/no-exists"}], "bytes": -1})
        ),
        Some(json!({"dirs": []})),
        "a row that is no fact is dropped, a weight that is none is not said"
    );
    assert_eq!(said(json!(null)), None);
    assert!(
        ModelCacheFacts::clean(Some(&json!({"keep": 1}))).unwrap().get("engineData").is_none(),
        "a scout from before the folders says no block"
    );
}

#[test]
fn strata_s_shelf_reaches_the_board_with_its_limit_its_copies_and_its_disk_and_nothing_made_up() {
    let said = |work: Value| ModelCacheFacts::clean(Some(&json!({"keep": 1, "work": work}))).unwrap()["work"].clone();
    let full = said(json!({
        "dir": "/ssd/strata", "chosen": true, "bytes": 90, "modelsBytes": 70, "madeBytes": 20, "budgetBytes": 300, "budgetChosen": false,
        "budgetMaxBytes": 490, "disk": {"totalBytes": 1000, "freeBytes": 400}, "rotational": false,
        "models": [{"name": "q/q-00001-of-00002.gguf", "bytes": 60}, {"name": "", "bytes": 1}, {"name": "mtp.gguf", "bytes": -1}, {"name": "mtp-q2_0.gguf", "bytes": 10}],
    }));
    assert_eq!(
        full,
        json!({"dir": "/ssd/strata", "chosen": true, "bytes": 90, "modelsBytes": 70, "madeBytes": 20, "budgetBytes": 300, "budgetChosen": false,
               "budgetMaxBytes": 490, "disk": {"totalBytes": 1000, "freeBytes": 400}, "rotational": false,
               "models": [{"name": "q/q-00001-of-00002.gguf", "bytes": 60}, {"name": "mtp-q2_0.gguf", "bytes": 10}]}),
        "a row of no name or no size is no copy"
    );
    let quiet = said(json!({"dir": "/c/.strata", "chosen": false, "budgetBytes": 300, "budgetChosen": false}));
    assert_eq!(
        quiet,
        json!({"dir": "/c/.strata", "chosen": false, "bytes": null, "budgetBytes": 300, "budgetChosen": false}),
        "not measured: not said"
    );
    let odd = said(
        json!({"dir": "/s", "chosen": true, "rotational": "yes", "disk": {"freeBytes": 1}, "budgetBytes": -5, "budgetMaxBytes": "later"}),
    );
    assert_eq!(
        odd,
        json!({"dir": "/s", "chosen": true, "bytes": null, "disk": null}),
        "what is no fact is left out, a disk half said is null"
    );
}

/// Issue #502: a shelf's disk says which disk it is — the folder its file system is mounted on, and the block device under it by its
/// name in the machine's list of disks — so that the page finds the disk the shelf lies on. Both shelves of the GPU machine stand on one RAID 0
/// of two NVMe disks, `md127` on `/mnt/nvme`, and the record said only how big and how full. A scout before 2.72 names neither, and
/// the record then names neither: no empty name, no name made up.
#[test]
fn a_shelf_s_disk_says_which_disk_it_is_and_a_scout_that_does_not_say_names_none() {
    let raid = json!({"totalBytes": 916, "freeBytes": 205, "mount": "/mnt/nvme", "device": "md127"});
    let cleaned = ModelCacheFacts::clean(Some(
        &json!({"keep": 1, "disk": raid, "work": {"dir": "/mnt/nvme/strata", "chosen": true, "disk": raid}}),
    ))
    .unwrap();
    assert_eq!(cleaned["disk"], raid, "the model cache's disk, by its mount and its device");
    assert_eq!(cleaned["work"]["disk"], raid, "the SSD cache's, by the same words");
    let before = json!({"totalBytes": 916, "freeBytes": 205});
    assert_eq!(ModelCacheFacts::clean(Some(&json!({"keep": 1, "disk": before}))).unwrap()["disk"], before, "a scout before 2.72");
    // Negative: what is no mount and no name of a device is left out, and the figures stand without it.
    for (mount, device) in [
        (json!("relative/nvme"), json!("")),
        (json!(""), json!("/dev/md127")),
        (Value::Null, Value::Null),
        (json!(7), json!(["md127"])),
    ] {
        let said = json!({"totalBytes": 916, "freeBytes": 205, "mount": mount, "device": device});
        assert_eq!(ModelCacheFacts::clean(Some(&json!({"keep": 1, "disk": said}))).unwrap()["disk"], before, "{said}");
    }
    // The whole way: a report of the machine, its record, and `/api/model-places`, the answer the page reads its shelves from.
    let folder = crate::tests::TestFolder::new("shelf-disk-named");
    let app = crate::tests::TestApp::with_clock(&folder.path, &[], crate::tests::HandClock::at(1_000));
    let report = json!({"host": {"id": "sky", "name": "Sirius"}, "modelCache": {
        "keep": 1, "dir": "/mnt/nvme/llama-model-cache", "disk": raid,
        "work": {"dir": "/mnt/nvme/strata", "chosen": true, "bytes": 0, "disk": raid}}});
    crate::fleet::reports::FleetReads::of(&app).record(&report, false).unwrap();
    let places = MachineShelves::read(&app).places();
    let shelves = places[0]["shelves"].as_array().unwrap();
    let disks: Vec<&Value> = shelves.iter().map(|shelf| &shelf["disk"]).collect();
    assert_eq!(disks, [&raid, &raid], "both shelves of the machine, on the one disk they share");
}

#[test]
fn a_cell_that_writes_its_files_at_a_start_waits_for_a_folder_and_says_where_to_choose_it() {
    let refusal = |host: &Value, need: &ShelfNeed<'_>| {
        let mut doc = Map::new();
        Topology::of(&mut doc).hosts().insert(String::new(), host.clone());
        ModelCache::refuse_without_work(&doc, "", need)
    };
    let host = |work: Value| json!({"name": "gpu-box", "modelCache": {"keep": 1, "work": work}});
    assert!(refusal(&host(json!({"dir": "/mnt/hdd", "chosen": true})), &ShelfNeed::Runner("strata")).is_ok());
    let refused = refusal(&host(json!({"dir": "/home/u/cache", "chosen": false})), &ShelfNeed::Runner("strata")).unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(
        refused.message.contains("no folder is chosen for them on gpu-box")
            && refused.message.contains("open the “Disk” tab of the machine's page and press “Choose disk”"),
        "{}",
        refused.message
    );
    // Issue #772: the page says it in its own language, by the engine and the machine.
    let said = refused.answer();
    assert_eq!((&said["key"], &said["params"]), (&json!("cellStartNoFolder"), &json!({"engine": "strata", "host": "gpu-box"})));
    let older = refusal(&json!({"name": "gpu-box", "modelCache": {"keep": 1}}), &ShelfNeed::Runner("strata")).unwrap_err();
    assert!(older.message.contains("update the scout"), "a scout that does not say is no folder: {}", older.message);
    let unknown = refusal(&json!({}), &ShelfNeed::Runner("strata")).unwrap_err();
    assert!(unknown.message.contains("this machine"), "{}", unknown.message);
    // The page has words only where the machine says that nobody chose the place.
    let key = |host: &Value, need: &ShelfNeed<'_>| refusal(host, need).unwrap_err().said.map(|said| said.key);
    let (unchosen, unsaid) = (host(json!({"dir": "/home/u/cache", "chosen": false})), json!({"name": "gpu-box"}));
    assert_eq!(key(&unchosen, &ShelfNeed::Group("g1")), Some("onDemandJoinNoFolder"));
    assert_eq!((key(&unsaid, &ShelfNeed::Runner("strata")), key(&unsaid, &ShelfNeed::Group("g1"))), (None, None));
}

#[test]
fn a_move_under_way_and_one_that_failed_reach_the_board_as_the_scout_says_them() {
    let said = |extra: Value| {
        let mut raw = json!({"keep": 1});
        raw.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        ModelCacheFacts::clean(Some(&raw)).unwrap()
    };
    let moving = said(json!({"moving": {"what": "cache", "to": "/mnt/hdd", "doneBytes": 5, "totalBytes": 9}}));
    assert_eq!(moving["moving"], json!({"what": "cache", "to": "/mnt/hdd", "doneBytes": 5, "totalBytes": 9}));
    for bad in [
        json!({"what": "else", "to": "/a", "doneBytes": 1, "totalBytes": 2}),
        json!({"what": "work", "to": "a", "doneBytes": 1, "totalBytes": 2}),
        json!({"what": "work", "to": "/a", "totalBytes": 2}),
    ] {
        assert_eq!(said(json!({"moving": bad})).get("moving"), None, "{bad}");
    }
    assert_eq!(said(json!({"moveError": " x: no space "}))["moveError"], "x: no space");
    assert_eq!(said(json!({"moveError": ""})).get("moveError"), None);
}

const WORK_DELETE: &str = "/api/llama-node/cache/work/delete";

/// One row of the work shelf: the quant's name and the library's own relative paths it holds.
fn quant(name: &str, files: &[&str]) -> Value {
    json!({"name": name, "bytes": 10 * files.len() as i64, "files": files, "complete": true, "loading": false, "inUse": false})
}

/// The figures of a machine that keeps an SSD cache, with these copies in it.
fn work_figures(rows: &[Value]) -> Value {
    let mut said = figures(1);
    said["work"] = json!({"dir": "/mnt/nvme/ssd-cache", "chosen": true, "bytes": 99, "inventory": rows});
    said
}

/// The delete asks the scout received, in order.
fn delete_asks(scout: &StandInScout) -> Vec<Value> {
    scout.calls().into_iter().filter(|(_, path, _)| path == WORK_DELETE).map(|(_, _, body)| body).collect()
}

#[test]
fn a_deleted_file_takes_the_work_copy_that_holds_it_and_no_sibling() {
    let gone = quant("vendor/model/Q4_K_M", &["vendor/model/Q4_K_M/model.gguf"]);
    let sibling = quant("vendor/model/Q8_0", &["vendor/model/Q8_0/model.gguf"]);
    let (_folder, app, scout) = work_machine(
        "takes",
        vec![(FIGURES, ok_with(&work_figures(&[gone, sibling]))), (WORK_DELETE, ok_with(&json!({"ok": true, "freedBytes": 10})))],
    );
    let said = ModelCache::of(&app).delete_work_copies(&["vendor/model/Q4_K_M/model.gguf".to_string()]);
    assert_eq!(said, json!([{"hostId": "box", "name": "vendor/model/Q4_K_M", "ok": true, "freedBytes": 10}]));
    assert_eq!(
        delete_asks(&scout),
        [json!({"name": "vendor/model/Q4_K_M", "expectBytes": 10, "expectFiles": ["vendor/model/Q4_K_M/model.gguf"]})],
        "the scout is asked once, for the exact snapshot its inventory showed"
    );
}

#[test]
fn a_deleted_folder_takes_the_copies_under_it_but_not_a_quant_with_a_longer_name() {
    let split = quant(
        "vendor/model/Q4_K_M",
        &["vendor/model/Q4_K_M/model-00001-of-00002.gguf", "vendor/model/Q4_K_M/model-00002-of-00002.gguf"],
    );
    let longer = quant("vendor/model/Q4_K_M-extra", &["vendor/model/Q4_K_M-extra/model.gguf"]);
    let (_folder, app, scout) = work_machine(
        "folder",
        vec![(FIGURES, ok_with(&work_figures(&[split, longer]))), (WORK_DELETE, ok_with(&json!({"ok": true, "freedBytes": 20})))],
    );
    let said = ModelCache::of(&app).delete_work_copies(&["vendor/model/Q4_K_M".to_string()]);
    assert_eq!(said, json!([{"hostId": "box", "name": "vendor/model/Q4_K_M", "ok": true, "freedBytes": 20}]));
    assert_eq!(
        delete_asks(&scout),
        [json!({"name": "vendor/model/Q4_K_M", "expectBytes": 20,
                "expectFiles": ["vendor/model/Q4_K_M/model-00001-of-00002.gguf", "vendor/model/Q4_K_M/model-00002-of-00002.gguf"]})],
        "both parts go in one ask; the quant whose name only starts the same is not touched"
    );
}

#[test]
fn a_copy_a_cell_holds_or_a_download_writes_stays_and_the_scout_is_not_asked() {
    let mut held = quant("vendor/model/Q4_K_M", &["vendor/model/Q4_K_M/model.gguf"]);
    held["inUse"] = json!(true);
    let mut writing = quant("vendor/model/Q8_0", &["vendor/model/Q8_0/model.gguf"]);
    writing["loading"] = json!(true);
    let (_folder, app, scout) = work_machine("held", vec![(FIGURES, ok_with(&work_figures(&[held, writing])))]);
    let said = ModelCache::of(&app).delete_work_copies(&["vendor/model".to_string()]);
    assert_eq!(
        said,
        json!([
            {"hostId": "box", "name": "vendor/model/Q4_K_M", "ok": false, "why": "in use"},
            {"hostId": "box", "name": "vendor/model/Q8_0", "ok": false, "why": "in use"},
        ])
    );
    assert!(delete_asks(&scout).is_empty(), "a busy copy is never asked to be deleted");
}

#[test]
fn a_machine_that_keeps_no_strata_folder_is_not_asked() {
    let (_folder, app, scout) = machine("nowork", vec![(FIGURES, ok_with(&figures(1)))]);
    let said = ModelCache::of(&app).delete_work_copies(&["vendor/model/Q4_K_M".to_string()]);
    assert_eq!(said, json!([]));
    assert_eq!(scout.calls(), [], "no folder, no copies to take: the scout is not even asked for its figures");
}

#[test]
fn a_machine_that_does_not_answer_is_said_so_not_failed() {
    let (_folder, app, _scout) = work_machine("silent", Vec::new());
    let said = ModelCache::of(&app).delete_work_copies(&["vendor/model/Q4_K_M".to_string()]);
    assert_eq!(said, json!([{"hostId": "box", "ok": false, "why": "the scout did not answer"}]));
}

#[test]
fn a_scout_that_refuses_the_copy_says_why_in_its_own_words() {
    let row = quant("vendor/model/Q4_K_M", &["vendor/model/Q4_K_M/model.gguf"]);
    let (_folder, app, _scout) = work_machine(
        "refused",
        vec![
            (FIGURES, ok_with(&work_figures(&[row]))),
            (WORK_DELETE, refused_with("409 Conflict", "this quant is in use; stop its cells before deleting it")),
        ],
    );
    let said = ModelCache::of(&app).delete_work_copies(&["vendor/model/Q4_K_M".to_string()]);
    assert_eq!(
        said,
        json!([{"hostId": "box", "name": "vendor/model/Q4_K_M", "ok": false, "why": "box: this quant is in use; stop its cells before deleting it"}]),
        "the scout's own words, with the machine's name so a fleet's answers can be told apart"
    );
}

/// Before a copy is deleted by hand the page says whether it is the last: the machine asks the library about it by the rule its own clearing goes by.
#[test]
fn the_window_of_a_deletion_is_told_what_the_library_has() {
    const PAIR: &str = "/api/llama-node/cache/work/pair?name=vendor%2Fmy%20model%2FQ4";
    let said = json!({"ok": true, "name": "vendor/my model/Q4", "pair": "none"});
    let (_folder, app, scout) = machine("pair", vec![(PAIR, ok_with(&said))]);
    let cache = ModelCache::of(&app);
    let got = cache.pair_of_quant(" box ", " vendor/my model/Q4 ").unwrap();
    assert_eq!(got, json!({"ok": true, "hostId": "box", "look": said}));
    assert_eq!(scout.calls(), [("GET".to_string(), PAIR.to_string(), Value::Null)]);
    assert_eq!(cache.pair_of_quant("box", "  ").unwrap_err().status, 400);
    assert_eq!(scout.calls().len(), 1, "a question of nothing goes to nobody");

    let (_folder, app, _scout) = machine("pair-before", Vec::new());
    let got = ModelCache::of(&app).pair_of_quant("box", "vendor/my model/Q4").unwrap();
    assert_eq!(got["look"], Value::Null, "a scout of before asked nobody: that is not «the library has none»");

    let (_folder, app, _scout) = machine("pair-gone", vec![(PAIR, refused_with("409 Conflict", "no longer in the cache"))]);
    let refused = ModelCache::of(&app).pair_of_quant("box", "vendor/my model/Q4").unwrap_err();
    assert_eq!((refused.status, refused.message.as_str()), (502, "box: no longer in the cache"));
}

/// The look as the scout is asked it: the folder, and the formats of one weight file the catalog's packages declare (#435).
const LOOK: &str = "/api/llama-node/cache/library?path=%2FVolumes%2Fmy%20models&formats=basalt";

#[test]
fn a_folder_is_looked_at_by_the_machine_s_scout_and_its_answer_comes_back_as_it_came() {
    let look = json!({"ok": true, "path": "/Volumes/my models", "state": "folder", "marked": true, "name": "Main", "models": 12, "more": false});
    let (_folder, app, scout) = machine("look", vec![(LOOK, ok_with(&look))]);
    let got = ModelCache::of(&app).look_at_library(" box ", " /Volumes/my models ").unwrap();
    assert_eq!(got, json!({"ok": true, "hostId": "box", "look": look}));
    assert_eq!(
        scout.calls(),
        [("GET".to_string(), LOOK.to_string(), Value::Null)],
        "the path trimmed and escaped whole, a space too, and the formats the packages declare: the scout reads none"
    );
    let missing = json!({"ok": true, "path": "/Volumes/my models", "state": "missing"});
    let (_folder, app, _scout) = machine("missing", vec![(LOOK, ok_with(&missing))]);
    assert_eq!(
        ModelCache::of(&app).look_at_library("box", "/Volumes/my models").unwrap()["look"],
        missing,
        "a folder that is not there is the scout's answer too: said, not refused"
    );
}

/// Issue #722: an ending the operator added goes to the machine with the packages' words, in the one list `weight_formats` gathers. A
/// word taken back leaves the list as it was: the scout counts by what the caravan counts by, and by nothing of its own.
#[test]
fn the_scout_is_told_the_endings_the_operator_added_along_with_the_packages_ones() {
    let with = "/api/llama-node/cache/library?path=%2Fmodels&formats=basalt%2Cstrata";
    let back = "/api/llama-node/cache/library?path=%2Fmodels&formats=basalt";
    let look =
        json!({"ok": true, "path": "/models", "state": "folder", "marked": true, "name": "Main", "models": 13, "more": false});
    let (_folder, app, scout) = machine("spoken-endings", vec![(with, ok_with(&look)), (back, ok_with(&look))]);
    app.runners.spoken(vec!["strata".to_string()]);
    ModelCache::of(&app).look_at_library("box", "/models").unwrap();
    app.runners.spoken(Vec::new());
    ModelCache::of(&app).look_at_library("box", "/models").unwrap();
    assert_eq!(
        scout.calls(),
        [("GET".to_string(), with.to_string(), Value::Null), ("GET".to_string(), back.to_string(), Value::Null)],
        "the packages' words first and the operator's after them; a word taken back leaves the list as it was"
    );
}

#[test]
fn a_scout_of_before_cannot_look_and_its_silence_is_no_folder() {
    let (_folder, app, scout) = machine("before", Vec::new());
    let got = ModelCache::of(&app).look_at_library("box", "/Volumes/my models").unwrap();
    assert_eq!(
        got,
        json!({"ok": true, "hostId": "box", "look": null}),
        "a 404: nobody looked — not a folder that is not there, and not one that is"
    );
    assert_eq!(scout.calls().len(), 1);
}

#[test]
fn a_look_without_a_folder_or_a_machine_is_refused_before_the_scout_is_asked() {
    let (_folder, app, scout) = machine("nolook", Vec::new());
    let cache = ModelCache::of(&app);
    for path in ["", "   "] {
        assert_eq!(cache.look_at_library("box", path).err().map(|refused| refused.status), Some(400), "{path:?}");
    }
    assert_eq!(cache.look_at_library("ghost", "/Volumes/x").err().map(|refused| refused.status), Some(404));
    assert_eq!(cache.look_at_library("", "/Volumes/x").err().map(|refused| refused.status), Some(400), "no machine named");
    assert_eq!(scout.calls(), []);
}

#[test]
fn a_scout_that_cannot_look_is_a_refusal_in_its_words_and_never_the_board_s_own_status() {
    for (name, answer, words) in [
        ("broken", refused_with("500 Oops", "no disk"), "box: no disk"),
        ("tokened", refused_with("401 Unauthorized", "fleet token required"), "box: fleet token required"),
    ] {
        let (_folder, app, _scout) = machine(name, vec![(LOOK, answer)]);
        let refused = ModelCache::of(&app).look_at_library("box", "/Volumes/my models").unwrap_err();
        assert_eq!(
            (refused.status, refused.message.as_str()),
            (502, words),
            "{name}: the scout's words; a scout's 401 passed on would read as the board's own session lost"
        );
    }
}

const RENAME: &str = "/api/llama-node/cache/rename";

/// A controller whose machine `box` reports a cache and this scout version, its scout answering by this table.
fn renaming_machine(
    name: &str,
    version: &str,
    table: Vec<(&'static str, String)>,
) -> (crate::tests::TestFolder, std::sync::Arc<App>, StandInScout) {
    let (folder, app, scout) = work_machine(name, table);
    app.admin.saving(|doc| Coerce::put(&mut doc["topology"]["hosts"]["box"], "scoutVersion", json!(version)));
    (folder, app, scout)
}

/// The rename asks the scout received, in order.
fn rename_asks(scout: &StandInScout) -> Vec<Value> {
    scout.calls().into_iter().filter(|(_, path, _)| path == RENAME).map(|(_, _, body)| body).collect()
}

/// The controller's half of the issue's second check (#216): after a rename every machine is asked to move its copies to the new path,
/// once, with both paths — a machine never asked would keep looking for its copy by the old one.
#[test]
fn a_rename_asks_each_machine_that_keeps_a_cache_to_move_its_copies_and_counts_what_moved() {
    let said = json!({"ok": true, "shelves": [{"shelf": "cache", "renamed": []}, {"shelf": "work", "renamed": [{"from": "M/a/Q/x.gguf", "to": "M/a/Q2/x.gguf"}]}]});
    let (_folder, app, scout) = renaming_machine("rename-asks", "2.55.0", vec![(RENAME, ok_with(&said))]);
    let outcome = ModelCache::of(&app).rename_copies("M/a/Q", "M/a/Q2");
    assert_eq!(outcome, json!([{"hostId": "box", "ok": true, "renamed": 1}]));
    assert_eq!(rename_asks(&scout), [json!({"from": "M/a/Q", "to": "M/a/Q2"})]);
}

#[test]
fn a_shelf_that_refuses_is_named_with_its_words_and_what_the_other_moved() {
    let said = json!({"ok": false, "shelves": [{"shelf": "cache", "renamed": [{"from": "a", "to": "b"}]}, {"shelf": "work", "error": "a running cell reads M/a/Q/x.gguf in the SSD cache: the copy keeps its path"}]});
    let (_folder, app, _scout) = renaming_machine("rename-refused", "2.55.0", vec![(RENAME, ok_with(&said))]);
    assert_eq!(
        ModelCache::of(&app).rename_copies("M/a/Q", "M/a/Q2"),
        json!([{"hostId": "box", "ok": false, "code": "shelf-refused", "renamed": 1, "shelves": ["work"],
            "why": "work: a running cell reads M/a/Q/x.gguf in the SSD cache: the copy keeps its path"}])
    );
}

#[test]
fn a_scout_too_old_to_rename_is_not_asked_and_one_that_says_nothing_of_its_copies_is_no_yes() {
    let (_folder, app, scout) = renaming_machine("rename-old", "2.54.0", Vec::new());
    let outcome = ModelCache::of(&app).rename_copies("M/a/Q", "M/a/Q2");
    assert_eq!(
        (&outcome[0]["ok"], &outcome[0]["code"], &outcome[0]["version"], &outcome[0]["needs"]),
        (&json!(false), &json!("scout-old"), &json!("2.54.0"), &json!("2.55.0")),
        "the page is given the code it names this by and the two versions its words fill in (issue #240)"
    );
    assert!(Coerce::text(outcome[0].get("why")).contains("2.55.0"), "{outcome}");
    assert_eq!(scout.calls(), [], "an old scout is not asked what it cannot do");
    let (_folder, app, _scout) = renaming_machine("rename-mute", "2.55.0", vec![(RENAME, ok_with(&json!({"ok": true})))]);
    assert_eq!(
        ModelCache::of(&app).rename_copies("M/a/Q", "M/a/Q2"),
        json!([{"hostId": "box", "ok": false, "code": "no-answer", "why": "the scout's answer says nothing of its copies"}])
    );
}

#[test]
fn a_machine_that_does_not_answer_or_keeps_no_cache_is_said_so_or_left_alone() {
    let (_folder, app, _scout) = renaming_machine("rename-silent", "2.55.0", Vec::new());
    let outcome = ModelCache::of(&app).rename_copies("M/a/Q", "M/a/Q2");
    assert_eq!((&outcome[0]["hostId"], &outcome[0]["ok"]), (&json!("box"), &json!(false)), "{outcome}");
    assert_eq!(outcome[0]["code"], json!("not-reached"), "the page names this outcome without the server's sentence: {outcome}");
    assert!(
        outcome[0].get("why").is_some_and(|why| !Coerce::text(Some(why)).is_empty()),
        "the failure is in words too: {outcome}"
    );
    let (_folder, app, scout) = machine("rename-nocache", Vec::new());
    app.admin.saving(|doc| doc["topology"]["hosts"]["box"].as_object_mut().unwrap().remove("modelCache"));
    assert_eq!(ModelCache::of(&app).rename_copies("M/a/Q", "M/a/Q2"), json!([]));
    assert_eq!(scout.calls(), [], "a machine that reports no cache keeps no copy the board knows of");
}

/// The record this controller's is: four machines that keep a cache in four states, one that does not keep one at all, and a stand-in scout
/// that must not hear a word (issue #240).
fn copy_keepers(
    name: &str,
    now: i64,
) -> (crate::tests::TestFolder, std::sync::Arc<App>, StandInScout, std::sync::Arc<crate::tests::HandClock>) {
    let scout = StandInScout::answering(Vec::new());
    let folder = crate::tests::TestFolder::new(&format!("cache-{name}"));
    let clock = crate::tests::HandClock::at(now as u64);
    let app = crate::tests::TestApp::with_clock(&folder.path, &[], clock.clone());
    let address = scout.address.clone();
    app.admin.saving(|doc| {
        doc.insert(
            "topology".to_string(),
            json!({"hosts": {
                "box": {"id": "box", "name": "Box", "agentUrl": address, "lastSeen": now,
                        "modelCache": {"keep": 1, "copies": {"files": ["M/a/Q4/x.gguf", "M/a/Q4/y.gguf", "M/a/Q4_K_M/z.gguf"]}}},
                "cut": {"id": "cut", "lastSeen": now, "modelCache": {"keep": 1, "copies": {"files": ["P/x.gguf"], "more": true}}},
                "blind": {"id": "blind", "lastSeen": now, "modelCache": {"keep": 1}},
                "gone": {"id": "gone", "name": "Gone", "lastSeen": now - 4000,
                         "modelCache": {"keep": 1, "copies": {"files": ["M/a/Q4/z.gguf"]}}},
                "bare": {"id": "bare", "name": "Bare", "lastSeen": now},
            }}),
        );
    });
    (folder, app, scout, clock)
}

#[test]
fn the_copies_of_a_path_are_read_off_the_record_and_no_scout_is_asked() {
    // Issue #240, found on #238: the rename's window read the board's whole picture to answer «qui garde une copie», and a read of the picture
    // says a board is watched — half a minute of the tick pulling every scout every five seconds for a dialog three lines tall.
    let (_folder, app, scout, _) = copy_keepers("copies-of-a-path", 8_640_000);
    let said = ModelCache::of(&app).copies_at("M/a/Q4");
    assert_eq!(
        said.as_array().unwrap().iter().collect::<Vec<_>>(),
        [
            &json!({"id": "box", "name": "Box", "online": true, "waiting": false, "held": 2}),
            &json!({"id": "gone", "name": "Gone", "online": false, "waiting": false, "held": 1}),
            &json!({"id": "blind", "name": "blind", "online": true, "waiting": false, "held": Value::Null}),
            &json!({"id": "cut", "name": "cut", "online": true, "waiting": false, "held": Value::Null}),
        ],
        "each machine that keeps a cache is said, by the name it answers by and whether it answers: two copies under the folder and not the \
         neighbour whose name only starts the same; a list cut short and a scout that names no copies are `held: null`, not a zero; a machine \
         whose reports stopped holds what it last said; the machine that keeps no cache is not in the answer at all"
    );
    assert_eq!(
        scout.calls(),
        [],
        "negative: the read asks nothing of the fleet — the record the reports fill is what it answers from"
    );
}

/// The record of issue #252: one machine whose SSD shelf keeps a copy of a quant and whose cells made packs there, one machine whose model
/// cache says only some of what it holds, one machine that keeps no cache — and a stand-in scout that must not hear a word. No machine's record
/// carries a `state`: the board computes it on every read (`HostRecord::COMPUTED`), and a fixture that stored one would let the answer pass
/// while it called every live machine offline.
fn shelf_keepers(name: &str, now: i64) -> (crate::tests::TestFolder, std::sync::Arc<App>, StandInScout) {
    let scout = StandInScout::answering(Vec::new());
    let folder = crate::tests::TestFolder::new(&format!("shelves-{name}"));
    let clock = crate::tests::HandClock::at(now as u64);
    let app = crate::tests::TestApp::with_clock(&folder.path, &[], clock.clone());
    let address = scout.address.clone();
    app.admin.saving(|doc| {
        doc.insert(
            "topology".to_string(),
            json!({"hosts": {
                "sky": {"id": "sky", "name": "Sirius", "ip": "10.0.30.20", "agentUrl": address,
                        "lastSeen": now, "modelCache": {
                    "keep": 1, "dir": "/home/sirius/cache", "copies": {"files": ["M/b/token.gguf"]},
                    "disk": {"totalBytes": 982240026624u64, "freeBytes": 562630516736u64},
                    "work": {"dir": "/mnt/nvme/shelf", "chosen": true, "bytes": 742000000000u64, "modelsBytes": 740600000000u64,
                             "madeBytes": 1400000000u64, "budgetBytes": 1073741824u64,
                             "disk": {"totalBytes": 982240026624u64, "freeBytes": 240000000000u64}, "rotational": false,
                             "inventory": [{"name": "M/a/Q8", "bytes": 507954227008u64, "files": ["M/a/Q8/x-00001-of-00010.gguf",
                                     "M/a/Q8/x-00002-of-00010.gguf"], "complete": true, "inUse": false, "loading": false},
                                    {"name": "M/c/base", "bytes": 4700000000u64, "files": ["M/c/base/base.gguf"], "complete": true}],
                             "made": [{"name": ".cells/ca644962c", "bytes": 1400000000u64}], "madeMore": true}}},
                "cut": {"id": "cut", "ip": "10.0.30.21", "lastSeen": now, "modelCache": {
                    "keep": 1, "dir": "/home/cut/cache", "copies": {"files": ["M/a/Q8/x-00001-of-00010.gguf"], "more": true}}},
                "bare": {"id": "bare", "name": "Bare", "lastSeen": now},
            }}),
        );
    });
    (folder, app, scout)
}

#[test]
fn the_board_name_follows_the_machine_and_its_copies() {
    let (_folder, app, _scout) = shelf_keepers("alias", 8_640_000);
    app.admin.saving(|doc| {
        Topology::of(doc).aliases().insert("sky".into(), json!(" Studio "));
    });
    let shelves = MachineShelves::read(&app).places();
    let rename = ModelCache::of(&app).copies_at("M");
    assert_eq!(
        json!([shelves[0]["host"], shelves[0]["shelves"][1]["copies"][0]["host"], rename[0]["name"]]),
        json!(["Studio", "Studio", "Studio"])
    );
    assert_eq!(rename[1]["name"], "cut");
    assert_eq!(app.admin.read(|doc| doc["topology"]["hosts"]["sky"]["name"].clone()), "Sirius");
}

#[test]
fn a_shelf_says_where_else_a_library_file_lies() {
    // Issue #252: the copies of a 474 GiB quant were drawn only on that machine's own card, and the row on /models — the page a person opens
    // when he asks where a model is — said nothing of them.
    let (_folder, app, scout) = shelf_keepers("where-a-file-lies", 8_640_000);
    let shelves = MachineShelves::read(&app);
    let places = shelves.places();
    let places = places.as_array().unwrap();
    assert_eq!(places.len(), 2, "the machine that keeps no cache is not in the answer: nothing was asked of it");
    let sky = &places[0];
    assert_eq!(
        json!([sky["hostId"], sky["host"], sky["online"], sky["waiting"]]),
        json!(["sky", "Sirius", true, false]),
        "a shelf is said by the machine that keeps it, named as the board names it"
    );
    let shelf_words: Vec<&str> = sky["shelves"].as_array().unwrap().iter().map(|shelf| shelf["word"].as_str().unwrap()).collect();
    assert_eq!(
        shelf_words,
        ["work", "cache"],
        "both shelves a machine reports are places, the engines' SSD cache and the model cache"
    );
    let work = &sky["shelves"][0];
    assert_eq!(
        json!([work["dir"], work["madeBytes"], work["rotational"], work["disk"]["freeBytes"], work["copiesMore"]]),
        json!(["/mnt/nvme/shelf", 1400000000u64, false, 240000000000u64, Value::Null]),
        "the shelf's folder, what its cells made there, and the disk it lies on — the words the machine page already shows, in the same answer"
    );
    assert_eq!(
        work["copies"].as_array().unwrap()[0],
        json!({"hostId": "sky", "host": "Sirius", "shelf": "work", "dir": "/mnt/nvme/shelf", "name": "M/a/Q8",
               "bytes": 507954227008u64, "complete": true, "inUse": false}),
        "a copy names the machine, the folder it lies under, the library path it is a copy of, and what it weighs"
    );
    assert_eq!(
        work["made"],
        json!([{"name": ".cells/ca644962c", "bytes": 1400000000u64}]),
        "what the cells made on the shelf is named folder by folder, and not only summed (issue #252)"
    );
    assert_eq!(work["madeMore"], json!(true), "the report says it carries the biggest folders and not all of them");
    let cache = &sky["shelves"][1];
    assert_eq!(
        cache["copies"].as_array().unwrap()[0],
        json!({"hostId": "sky", "host": "Sirius", "shelf": "cache", "dir": "/home/sirius/cache", "name": "M/b/token.gguf",
               "bytes": Value::Null, "complete": Value::Null, "inUse": Value::Null}),
        "the model cache names its files and does not weigh them: `bytes: null` is the machine not weighing this, not a file of no size"
    );
    assert_eq!(
        shelves.holds("M/a/Q8/x-00002-of-00010.gguf").0,
        [json!({"hostId": "sky", "host": "Sirius", "shelf": "work", "dir": "/mnt/nvme/shelf", "name": "M/a/Q8",
                "bytes": 507954227008u64, "complete": true, "inUse": false})],
        "a part of a split quant is found by the folder it lies in — the one rule of what a copy is a copy of, the rename reads the same"
    );
    assert_eq!(
        shelves.holds("M/a/Q4/x.gguf").0,
        Vec::<Value>::new(),
        "a path no machine names has no copies, and that emptiness was measured"
    );
    assert_eq!(
        scout.calls(),
        [],
        "negative: the read asks nothing of the fleet — a page of several hundred rows would otherwise wake every scout"
    );
}

/// Issue #787: the models of an on-demand group start from the SSD cache alone, and the machine names what that one keeps. A machine that names nothing lacks nothing
/// by that, and half a copy starts no model.
#[test]
fn a_machine_lacks_what_its_ssd_cache_names_no_whole_copy_of() {
    let (_folder, app, _scout) = shelf_keepers("lacks", 8_640_000);
    let lacks = |host: &str, file: &str| MachineShelves::read(&app).lacks(host, file);
    let work =
        |change: &dyn Fn(&mut Value)| app.admin.saving(|doc| change(&mut doc["topology"]["hosts"]["sky"]["modelCache"]["work"]));
    let part = "M/a/Q8/x-00001-of-00010.gguf";
    for (file, lacked) in [(part, false), ("M/c/base/base.gguf", false), ("M/a/Q4/x.gguf", true), ("M/b/token.gguf", true)] {
        assert_eq!(lacks("sky", file), lacked, "{file}: the model cache is another shelf");
    }
    for host in ["cut", "bare", "nobody"] {
        assert!(!lacks(host, "M/a/Q4/x.gguf"), "{host} names no SSD cache");
    }
    app.admin.saving(|doc| {
        let other = json!({"dir": "/mnt/shelf", "chosen": true, "inventory": [{"name": "M/a/Q4", "complete": true}]});
        doc["topology"]["hosts"]["cut"]["modelCache"]["work"] = other;
    });
    for (host, lacked) in [("cut", false), ("sky", true)] {
        assert_eq!(lacks(host, "M/a/Q4/x.gguf"), lacked, "{host}: a copy on another machine starts no model here");
    }
    for (said, lacked) in [(json!(false), true), (Value::Null, false)] {
        work(&|work| work["inventory"][0]["complete"] = said.clone());
        assert_eq!(lacks("sky", part), lacked, "whole: {said}");
    }
    work(&|work| work["inventory"] = json!([]));
    assert!(lacks("sky", part), "an empty shelf is a word");
    work(&|work| drop(Coerce::take(work, "inventory")));
    assert!(!lacks("sky", part), "a scout from before it names nothing");
}

#[test]
fn a_row_learns_where_else_its_file_lies_and_a_library_row_does_not_ask() {
    // Issue #252: the row of a file, and the row of a file of another library, are not the same question — a machine's shelf keeps a copy of
    // what this controller's library holds, and answering for the other would be a guess about the shelf.
    let (_folder, app, _) = shelf_keepers("row-words", 8_640_000);
    let shelves = ShelfReader::of(&app);
    let part = json!({"path": "M/a/Q8/x-00001-of-00010.gguf", "sizeGb": 47.3});
    let said = shelves.words(&part);
    assert_eq!(
        said.get("alsoCut"),
        Some(&json!(true)),
        "one machine cut its list short: the row says its answer is not the whole story, rather than naming the machines it managed to count"
    );
    let rows = said.get("alsoOn").unwrap().as_array().unwrap();
    assert_eq!(
        json!([rows[0]["host"], rows[0]["dir"], rows[1]["host"], rows[1]["shelf"]]),
        json!(["Sirius", "/mnt/nvme/shelf", "cut", "cache"]),
        "both machines that say the copy are named, each with the folder it lies in"
    );
    let folder = json!({"path": "M/a/Q8", "sizeGb": 473.07});
    assert_eq!(
        shelves.words(&folder).get("alsoOn").unwrap().as_array().unwrap().len(),
        1,
        "the row of the folder itself is asked the same way, by the same rule"
    );
    let library =
        json!({"path": "M/a/Q8/x-00001-of-00010.gguf", "store": {"id": "nas", "name": "NAS share"}, "libraryOnly": true});
    assert!(
        shelves.words(&library).is_empty(),
        "negative: a row of another library gains no word at all — it has no copies on these shelves, and an empty `alsoOn` would read as \
         «the machines were asked and none holds it»"
    );
}

#[test]
fn a_machine_that_names_no_folder_is_no_place_and_no_row_is_touched() {
    // Issue #252: a scout that reports a cache and names no folder for it has nothing to say about copies. Drawing it as a place with an empty
    // list would say «we looked and it holds nothing», which is a different fact — and the rows would carry `alsoOn: []` as a measured answer.
    let (_folder, app, _) = shelf_keepers("no-folder", 8_640_000);
    app.admin.saving(|doc| {
        let hosts = doc["topology"]["hosts"].as_object_mut().unwrap();
        hosts.remove("sky");
        hosts.remove("cut");
        hosts.insert(
            "blind".to_string(),
            json!({"id": "blind", "name": "Blind", "state": "online", "ip": "10.0.30.30", "lastSeen": 8_640_000,
                   "modelCache": {"keep": 1}}),
        );
    });
    let shelves = ShelfReader::of(&app);
    assert!(shelves.silent(), "nobody named a folder, so there is no place and no copy anywhere");
    assert_eq!(
        shelves.words(&json!({"path": "M/a/Q8/x.gguf"})),
        Map::new(),
        "negative: a row gains no `alsoOn` at all — not an empty list, which a page would read as «the machines were asked and none holds it»"
    );
}

#[test]
fn a_shelf_the_operator_never_chose_is_no_place_and_its_folder_stays_on_the_machine_page() {
    // Issue #252: a machine whose SSD shelf was never chosen says the folder and nothing else — the scout measures nothing there and refuses a
    // start that needs it. Naming that folder among the places a model lies in would be a promise of a copy that cannot exist.
    let (_folder, app, _) = shelf_keepers("unchosen-shelf", 8_640_000);
    app.admin.saving(|doc| {
        let sky = doc["topology"]["hosts"]["sky"]["modelCache"]["work"].as_object_mut().unwrap();
        sky.insert("chosen".to_string(), json!(false));
        sky.remove("inventory");
        sky.remove("made");
    });
    let shelves = MachineShelves::read(&app);
    let sky = shelves.places().as_array().unwrap().iter().find(|place| place["hostId"] == json!("sky")).unwrap().clone();
    let words: Vec<&str> = sky["shelves"].as_array().unwrap().iter().map(|shelf| shelf["word"].as_str().unwrap()).collect();
    assert_eq!(words, ["cache"], "the machine's model cache is still a place; the shelf nobody chose is not");
    assert_eq!(
        shelves.holds("M/a/Q8/x-00001-of-00010.gguf").0,
        [
            json!({"hostId": "cut", "host": "cut", "shelf": "cache", "dir": "/home/cut/cache", "name": "M/a/Q8/x-00001-of-00010.gguf",
                "bytes": Value::Null, "complete": Value::Null, "inUse": Value::Null})
        ],
        "and nothing is said to lie on the shelf that was never chosen"
    );
}

#[test]
fn a_place_says_whether_the_machine_answers_and_never_calls_a_live_one_offline() {
    // Issue #252, seen on the live board the day the route shipped: `/api/model-places` answered `online: false` of both machines that keep a
    // shelf, both of which had reported seconds before. The answer asked the record for its `state`, and a record keeps none — the board
    // computes it from the moment of the last report (`HostRecord::COMPUTED`), so the missing word read as «not online». Absence drawn as a
    // normal value: the page cannot tell «this machine is offline» from «nobody looked at whether it answers».
    let (_folder, app, _) = shelf_keepers("liveness", 8_640_000);
    let liveness = || -> Vec<Value> {
        MachineShelves::read(&app)
            .places()
            .as_array()
            .unwrap()
            .iter()
            .map(|place| json!([place["hostId"], place["online"], place["waiting"]]))
            .collect()
    };
    assert_eq!(
        liveness(),
        [json!(["sky", true, false]), json!(["cut", true, false])],
        "both keepers reported within the time a report counts as current: the answer says them online"
    );
    app.admin.saving(|doc| {
        doc["topology"]["hosts"]["cut"]["lastSeen"] = json!(8_640_000 - 3_600);
        doc["topology"]["hosts"]["sky"].as_object_mut().unwrap().remove("lastSeen");
    });
    assert_eq!(
        liveness(),
        [json!(["sky", false, true]), json!(["cut", false, false])],
        "the three shapes are said apart: a machine not heard since this controller started waits for its first report, a machine heard an hour \
         ago is neither online nor waiting, and neither of them is drawn as the other"
    );
}

#[test]
fn file_facts_pass_through_both_inventories_without_guessing_missing_fields() {
    let cache = json!({"file":"x/a","bytes":0,"inUse":true,"lastRun":123});
    let work = json!({"file":"x/a","bytes":8,"inUse":false,"lastRun":null});
    let row = json!({"name":"x","files":["x/a"],"bytes":0,"fileFacts":[cache]});
    let raw = json!({"keep":2,"inventory":[row], "work":{"dir":"/fast","chosen":true,
        "inventory":[{"name":"x","files":["x/a"],"bytes":8,"fileFacts":[work]}]}});
    let result = ModelCacheFacts::clean(Some(&raw)).unwrap();
    assert_eq!(result["inventory"][0]["fileFacts"], json!([cache]));
    assert_eq!(result["work"]["inventory"][0]["fileFacts"], json!([work]));
    for bad in [
        json!(null),
        json!([cache, cache]),
        json!([{"file":"unknown","bytes":8,"inUse":true,"lastRun":1}]),
        json!([{"file":"x/a","inUse":false,"lastRun":1}]),
        json!([{"file":"x/a","bytes":1,"inUse":"true","lastRun":1}]),
    ] {
        let mut input = raw.clone();
        input["inventory"][0]["fileFacts"] = bad;
        let cleaned = ModelCacheFacts::clean(Some(&input)).unwrap();
        assert!(cleaned["inventory"][0].get("fileFacts").is_none());
        assert_eq!(cleaned["inventory"][0]["bytes"], 0);
    }
    let old = ModelCacheFacts::clean(Some(&json!({"keep":2,"inventory":[{"name":"x","files":["x/a"],"bytes":3}]}))).unwrap();
    assert!(old["inventory"][0].get("fileFacts").is_none());
}

#[test]
fn model_disk_reports_inventory_and_unknown_space_without_inventing_a_policy() {
    let raw = json!({"keep":1,"reserveBytes":20_u64<<30,"disk":{"totalBytes":100,"freeBytes":0},
        "inventory":[{"name":"a","files":["a.gguf"],"bytes":4,"inUse":true}],
        "engineData":{"dirs":[{"dir":"/else","exists":true,"disk":{"totalBytes":300,"freeBytes":55}}]}});
    let result = ModelCacheFacts::clean(Some(&raw)).unwrap();
    assert_eq!(result["reserveBytes"], 20_u64 << 30);
    assert_eq!(result["disk"]["freeBytes"], 0);
    assert_eq!(result["inventory"][0]["inUse"], true);
    assert_eq!(result["engineData"]["dirs"][0]["disk"]["freeBytes"], 55);
    let old = ModelCacheFacts::clean(Some(&json!({"keep":1}))).unwrap();
    assert!(old.get("reserveBytes").is_none() && old["disk"].is_null());
}

#[test]
fn model_disk_choice_is_never_sent_to_an_old_scout() {
    for supported in [false, true] {
        let mut facts = figures(1);
        if supported {
            Coerce::put(&mut facts, "reserveBytes", json!(20u64 << 30));
        }
        let route = "/api/llama-node/cache/work";
        let (_folder, app, scout) = machine(
            if supported { "current" } else { "legacy" },
            vec![(FIGURES, ok_with(&facts)), (route, ok_with(&json!({"ok":true})))],
        );
        let result = ModelCache::of(&app).work("box", Some(&json!("/mnt/data")), Some(&json!("disk")));
        if supported {
            result.unwrap();
            assert_eq!(scout.calls()[1], ("POST".into(), route.into(), json!({"path":"/mnt/data","how":"disk"})));
        } else {
            assert_eq!(result.unwrap_err().status, 409);
            assert_eq!(scout.calls().len(), 1);
        }
    }
}

#[test]
fn model_disk_preview_is_read_only_and_never_sent_as_a_folder_change() {
    let mut facts = figures(1);
    let body = json!({"hostId":"box","path":"/data","how":"preview","needBytes":100,"shelf":"cache","files":["a.gguf"]});
    let (_legacy, old, scout) = machine("preview-old", vec![(FIGURES, ok_with(&facts))]);
    assert_eq!(ModelCache::of(&old).work_request(&body).unwrap_err().status, 409);
    assert_eq!(scout.calls().len(), 1);
    Coerce::put(&mut facts, "reserveBytes", json!(20u64 << 30));
    let route = "/api/llama-node/cache/work";
    let (_new, app, scout) =
        machine("preview-new", vec![(FIGURES, ok_with(&facts)), (route, ok_with(&json!({"possible":false,"missingBytes":3})))]);
    let result = ModelCache::of(&app).work_request(&body).unwrap();
    assert_eq!(result["missingBytes"], 3);
    assert!(ModelCache::of(&app).work_request(&json!({"hostId":"box","needBytes":3})).is_err());
    assert_eq!(scout.calls().len(), 2);
    assert_eq!(
        scout.calls()[1],
        ("POST".into(), route.into(), json!({"path":"/data","how":"preview","needBytes":100,"shelf":"cache","files":["a.gguf"]}))
    );
}

/// #763: the refusal of a shelf is read by a person who may not read English. The machine says it by a key the pages have words for, and the figures of those words.
#[test]
fn a_shelf_s_refusal_keeps_the_key_the_pages_say_it_by() {
    let hold = |body: Value| {
        let text = body.to_string();
        let refused = format!("HTTP/1.1 409 Conflict\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len());
        let (_folder, app, _scout) = work_machine("keyed", vec![("/api/llama-node/cache/work/hold", refused)]);
        ModelCache::of(&app).hold_work("box", json!({}), 3.0, 20).unwrap_err()
    };
    let figures = json!({"need": "2.3", "free": "3.4", "reserve": "20", "missing": "18.9"});
    let full = hold(json!({"error": "not enough room", "key": "modelDiskNoRoom", "params": figures}));
    assert_eq!(
        (full.status, full.message.as_str()),
        (409, "box: not enough room"),
        "the words and the status are the machine's, as they were"
    );
    assert_eq!((&full.answer()["key"], &full.answer()["params"]), (&json!("modelDiskNoRoom"), &figures));
    let silent = hold(json!({"error": "the library did not answer", "key": "modelLibrarySilent", "params": {}}));
    assert_eq!((&silent.answer()["key"], &silent.answer()["params"]), (&json!("modelLibrarySilent"), &json!({})));
    for key in ["modelFileNotInLibrary", "modelFolderNotListed", "modelFileNotOurs", "modelFileAndFolder", "modelFolderMoving"] {
        let named = json!({"error": "no", "key": key, "params": {"file": "org/a.gguf"}});
        assert_eq!(hold(named).answer(), json!({"error": "box: no", "key": key, "params": {"file": "org/a.gguf"}}));
    }
    // A key no page has words for is no key: `error` is read. A scout of before says none.
    for body in [json!({"error": "no", "key": "somethingNewer", "params": {"a": "b"}}), json!({"error": "no"})] {
        assert_eq!(hold(body).answer(), json!({"error": "box: no"}));
    }
}
