//! The copies on the NAS with no network: the store in a folder of the test, pieces served by a stand-in on this machine's loopback.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::EngineCopies;
use super::inventory::{CopyChecked, CopyInventory, CopyPiece, PieceKind};
use super::job::CopyJobMemory;
use super::save::{CopyFetch, CopyWant};
use super::store::{CopyStore, StoreRefusal};
use super::wheels::CopyWheels;
use crate::app::App;
use crate::domain::engine_adds::EngineAdds;
use crate::domain::engine_icon::IconGiven;
use crate::domain::runner::PackageShelf;
use crate::tests::{CatalogBefore, StandIn, TestApp, TestFolder};
use plumbing::HttpClient;
use rules::EnginePlan;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

fn sha256(bytes: &[u8]) -> String {
    net::Sha256::of(bytes)
}

/// A stand-in serving `files`, (path, bytes) each, with their lengths; any other path is 404.
fn serving(files: &[(&str, &[u8])]) -> StandIn {
    let rows =
        files.iter().map(|(path, bytes)| ((*path).to_string(), "200 OK".to_string(), String::new(), bytes.to_vec())).collect();
    StandIn::table(rows)
}

fn want(kind: PieceKind, name: &str, url: String, bytes: &[u8]) -> CopyWant {
    CopyWant { kind, name: name.to_string(), url, sha256: sha256(bytes) }
}

/// A controller whose copies' folder is `<folder>/copies`, made by the test as the NAS share is mounted.
fn app_with_copies(folder: &TestFolder) -> Arc<App> {
    let copies = folder.path.join("copies");
    std::fs::create_dir_all(&copies).unwrap();
    TestApp::over(&folder.path, &[("CARAVAN_ENGINE_COPIES_DIR", copies.to_str().unwrap())])
}

fn plan(source: Value, fetch: Value) -> EnginePlan {
    EnginePlan::read(&json!({"engine": "sample", "source": source, "fetch": fetch})).unwrap()
}

fn ended(app: &App) -> Value {
    for _ in 0..600 {
        let status = app.engine_copies.status_since(0);
        if status["done"] == json!(true) {
            return status;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("the copy job did not end: {}", app.engine_copies.status_since(0));
}

#[test]
fn the_folder_is_never_made_and_one_inside_the_data_must_be_a_mount_of_its_own() {
    let folder = TestFolder::new("copies-folder");
    let root = folder.path.join("engines");
    let missing = CopyStore::new(root.clone(), None, 1 << 30);
    assert_eq!(missing.usable(), Err(StoreRefusal::Missing(root.clone())));
    assert!(missing.usable().unwrap_err().to_string().contains("deploy/nas/compose.yaml"), "the words say where it comes from");
    assert!(!root.exists(), "negative: asking about it made nothing");
    assert_eq!(missing.used(), 0, "a folder not there holds nothing");
    std::fs::create_dir_all(&root).unwrap();
    let inside = CopyStore::new(root.clone(), Some(folder.path.clone()), 1 << 30);
    assert_eq!(inside.usable(), Err(StoreRefusal::Inside(root.clone())), "a plain folder of the data would go into its backups");
    assert_eq!(inside.usable().unwrap_err().word(), "inside");
    let apart = CopyStore::new(root.clone(), Some(folder.path.join("data")), 1 << 30);
    assert_eq!(apart.usable(), Ok(()), "negative: a folder apart from the data takes copies");
}

#[test]
fn a_piece_is_kept_once_by_its_hash_and_goes_only_when_no_inventory_names_it() {
    let folder = TestFolder::new("copies-pieces");
    let store = CopyStore::new(folder.path.clone(), None, 1 << 30);
    let keep = |bytes: &[u8]| {
        let arrived = store.incoming().unwrap();
        std::fs::write(&arrived, bytes).unwrap();
        store.keep(&arrived, &sha256(bytes)).unwrap()
    };
    assert!(keep(b"shared"), "new");
    assert!(!keep(b"shared"), "kept already: the second goes");
    assert!(keep(b"own"));
    assert_eq!(store.used(), 9, "each file once");
    let piece = |bytes: &[u8], name: &str| CopyPiece {
        kind: PieceKind::Fetch,
        name: name.to_string(),
        url: Some(format!("https://example.org/{name}")),
        sha256: sha256(bytes),
        bytes: bytes.len() as u64,
        facts: serde_json::Map::new(),
    };
    let source = json!({"archive": {"url": "https://example.org/a.tar.gz", "sha256": "a".repeat(64), "version": "1"}});
    let inventory = |engine: &str, pieces: Vec<CopyPiece>| CopyInventory {
        engine: engine.to_string(),
        version: "1".to_string(),
        source: source.clone(),
        license: "MIT".to_string(),
        wheels: CopyWheels::of_pieces(&pieces),
        pieces,
        saved_by: "owner".to_string(),
        saved_at: 5,
        checked: CopyChecked { at: 5, how: "saved", broken: None },
    };
    store.write(&inventory("one", vec![piece(b"shared", "s.bin"), piece(b"own", "o.bin")])).unwrap();
    store.write(&inventory("two", vec![piece(b"shared", "s.bin")])).unwrap();
    assert_eq!(
        store.inventory("one", "1").unwrap().unwrap(),
        inventory("one", vec![piece(b"shared", "s.bin"), piece(b"own", "o.bin")])
    );
    assert_eq!(store.inventory("three", "1").unwrap(), None, "no copy is none, not an error");
    assert_eq!(store.remove("one", "1").unwrap(), (3, None), "its own piece went, the shared one stays");
    assert!(store.holds(&sha256(b"shared"), 6) && !store.holds(&sha256(b"own"), 3));
    std::fs::write(folder.path.join("versions/two/2.json"), "{not json").unwrap();
    store.write(&inventory("four", vec![piece(b"own", "o.bin")])).unwrap();
    let arrived = store.incoming().unwrap();
    std::fs::write(&arrived, b"own").unwrap();
    store.keep(&arrived, &sha256(b"own")).unwrap();
    let (freed, kept) = store.remove("four", "1").unwrap();
    assert_eq!(freed, 0, "an inventory that does not read may name a piece: none goes");
    assert!(kept.unwrap().contains("2.json"), "and the words say which");
    let listed = store.inventories();
    assert!(listed.iter().any(|read| read.as_ref().is_err_and(|(file, _)| file.ends_with("two/2.json"))), "said, not left out");
}

#[test]
fn an_inventory_reads_back_what_it_wrote_and_refuses_what_it_did_not() {
    let pieces = vec![CopyPiece {
        kind: PieceKind::Archive,
        name: "e.tar.gz".to_string(),
        url: Some("https://example.org/e.tar.gz".to_string()),
        sha256: "b".repeat(64),
        bytes: 7,
        facts: serde_json::Map::new(),
    }];
    let source = json!({"archive": {"url": "https://example.org/e.tar.gz", "sha256": "b".repeat(64), "version": "1"}});
    let plan = EnginePlan::read(&json!({"engine": "e", "source": source})).unwrap();
    let inventory = CopyInventory::of(&plan, "MIT", pieces, "owner", 9);
    assert_eq!((inventory.tag(), inventory.bytes()), ("e@1".to_string(), 7));
    assert_eq!(inventory.checked, CopyChecked { at: 9, how: "saved", broken: None }, "hashed as the pieces arrived");
    assert_eq!(CopyInventory::read(&inventory.json()).unwrap(), inventory);
    for (field, value, why) in [
        ("format", json!(2), "format 2"),
        ("pieces", json!([{"kind": "image"}]), "pieces[1].kind"),
        ("savedBy", json!(""), "savedBy"),
        ("checked", json!({"at": 1, "how": "guessed"}), "checked.how"),
        ("wheels", json!({"state": "held", "left": []}), "wheels: its wheels are said held, and no piece holds them"),
        ("wheels", json!({"state": "maybe"}), "wheels: state \"maybe\""),
    ] {
        let mut said = inventory.json();
        said[field] = value;
        let refused = CopyInventory::read(&said).unwrap_err();
        assert!(refused.starts_with(why), "{field}: {refused}");
    }
    let mut before = inventory.json();
    before.as_object_mut().unwrap().remove("wheels");
    let read = CopyInventory::read(&before).unwrap();
    assert_eq!(read.wheels, CopyWheels::Unsaid(CopyWheels::UNSAID.to_string()), "#323: written before copies said their wheels");
}

#[test]
fn an_inventory_lies_only_at_words_of_one_folder_each_and_one_that_does_not_read_is_said() {
    let folder = TestFolder::new("copies-inventory-file");
    let store = CopyStore::new(folder.path.clone(), None, 1 << 30);
    assert_eq!(store.inventory("sample", "1").unwrap(), None, "no copy of it: none");
    for (engine, version) in [("sample", "../escape"), ("../escape", "1"), ("sample", "")] {
        let refused = store.inventory(engine, version).unwrap_err();
        assert!(refused.ends_with("name no copy"), "negative: {engine:?} {version:?} reach no file: {refused}");
    }
    std::fs::create_dir_all(folder.path.join("versions/sample/1.json")).unwrap();
    let refused = store.inventory("sample", "1").unwrap_err();
    assert!(refused.contains("1.json"), "a file that does not read is said, not taken for no copy: {refused}");
}

#[test]
fn the_job_is_one_at_a_time_and_its_lines_are_read_on_from_where_the_reader_stands() {
    let job = CopyJobMemory::default();
    assert_eq!(job.status_since(0)["kind"], Value::Null, "no job yet is said so");
    job.begin("save", "e@1", 5).unwrap();
    let begun = job.status_since(0);
    assert_eq!(
        (begun["kind"].clone(), begun["tag"].clone(), begun["startedAt"].clone()),
        (json!("save"), json!("e@1"), json!(5))
    );
    assert_eq!(job.begin("check", "e@1", 6).unwrap_err().status, 409);
    job.say("one");
    job.say("two");
    let status = job.status_since(1);
    assert_eq!(
        (status["lines"].clone(), status["next"].clone(), status["running"].clone()),
        (json!(["two"]), json!(2), json!(true))
    );
    job.end(Err("it fell".to_string()), 7);
    let status = job.status_since(0);
    assert_eq!(
        (status["ok"].clone(), status["error"].clone(), status["lines"][2].clone()),
        (json!(false), json!("it fell"), json!("it fell"))
    );
    assert_eq!(job.running(), None);
    job.begin("check", "e@1", 8).unwrap();
    job.end(Ok(()), 9);
    assert_eq!(
        (job.status_since(0)["ok"].clone(), job.status_since(0)["lines"].clone()),
        (json!(true), json!([])),
        "a new job counts anew"
    );
}

#[test]
fn a_job_keeps_its_last_lines_and_says_how_many_went() {
    let job = CopyJobMemory::default();
    job.begin("save", "e@1", 1).unwrap();
    for line in 1..=CopyJobMemory::KEEP_LINES {
        job.say(&format!("line {line}"));
    }
    let full = job.status_since(0);
    assert_eq!(
        (full["lines"].as_array().map(Vec::len), full["dropped"].clone()),
        (Some(CopyJobMemory::KEEP_LINES), json!(0)),
        "all kept"
    );
    job.say("one more");
    let status = job.status_since(0);
    let lines = status["lines"].as_array().unwrap();
    assert_eq!(
        (lines.len(), lines[0].clone(), status["dropped"].clone(), status["next"].clone()),
        (CopyJobMemory::KEEP_LINES, json!("line 2"), json!(1), json!(CopyJobMemory::KEEP_LINES + 1)),
        "past the limit the oldest goes, and the reader is told"
    );
}

#[test]
fn a_piece_is_fetched_by_its_pin_and_one_of_another_sum_or_size_is_not_kept() {
    let folder = TestFolder::new("copies-fetch");
    let store = CopyStore::new(folder.path.clone(), None, 1 << 30);
    let job = CopyJobMemory::default();
    let http = HttpClient::new();
    let fetch = CopyFetch { http: &http, store: &store, job: &job };
    let stand_in = serving(&[("/k.bin", b"kernels"), ("/other.bin", b"other bytes")]);
    let good = want(PieceKind::Fetch, "k.bin", format!("{}/k.bin", stand_in.address()), b"kernels");
    let piece = fetch.take(&good).unwrap();
    assert_eq!((piece.bytes, piece.sha256.as_str()), (7, sha256(b"kernels").as_str()));
    let lines = job.status_since(0)["lines"].clone();
    let fetching = format!("fetching {}/k.bin", stand_in.address());
    let kept = format!("k.bin: its SHA-256 is the pinned one; kept as sha256/{}", sha256(b"kernels"));
    assert_eq!(
        lines,
        json!([fetching, "fetched 7 bytes of 7 bytes", kept]),
        "a small piece says its progress once, when it ends"
    );
    assert_eq!(std::fs::read(store.piece(&piece.sha256)).unwrap(), b"kernels");
    assert_eq!(fetch.take(&good).unwrap(), piece, "the store's own the second time");
    assert_eq!(stand_in.targets(), ["/k.bin"], "negative: asked once, the store holds it");
    let mut wrong = want(PieceKind::Fetch, "k.bin", format!("{}/other.bin", stand_in.address()), b"the pinned bytes");
    let refused = fetch.take(&wrong).unwrap_err();
    assert!(refused.starts_with(&format!("k.bin: its SHA-256 is {}", sha256(b"other bytes"))), "{refused}");
    assert!(!store.piece(&sha256(b"other bytes")).exists(), "what failed its pin is not kept");
    wrong.url = format!("{}/gone.bin", stand_in.address());
    wrong.sha256 = sha256(b"gone");
    assert_eq!(fetch.take(&wrong).unwrap_err(), "k.bin was not fetched: HTTP Error 404: Not Found");
    let incoming: Vec<_> = std::fs::read_dir(folder.path.join("incoming")).unwrap().collect();
    assert!(incoming.is_empty(), "nothing is left on its way in: {incoming:?}");
}

/// A piece cut short — fewer bytes than its answer said — is not kept, even at the right sum of what came: it is not the piece.
#[test]
fn a_piece_cut_short_is_not_kept() {
    let folder = TestFolder::new("copies-cut");
    let store = CopyStore::new(folder.path.clone(), None, 1 << 30);
    let job = CopyJobMemory::default();
    let http = HttpClient::new();
    let fetch = CopyFetch { http: &http, store: &store, job: &job };
    let stand_in = StandIn::serving(|_| b"HTTP/1.1 200 OK\r\nContent-Length: 20\r\nConnection: close\r\n\r\nshort".to_vec());
    let cut = want(PieceKind::Fetch, "c.bin", format!("{}/c.bin", stand_in.address()), b"short");
    let refused = fetch.take(&cut).unwrap_err();
    assert!(refused.starts_with("c.bin was not fetched: "), "{refused}");
    assert!(!store.piece(&sha256(b"short")).exists(), "negative: what came short is not the piece");
}

#[test]
fn a_piece_that_does_not_fit_under_the_limit_is_refused_before_its_first_byte() {
    let folder = TestFolder::new("copies-limit");
    let store = CopyStore::new(folder.path.clone(), None, 10);
    let job = CopyJobMemory::default();
    let http = HttpClient::new();
    let fetch = CopyFetch { http: &http, store: &store, job: &job };
    let stand_in = serving(&[("/big.bin", b"more than ten bytes"), ("/small.bin", b"ten bytes!")]);
    let big = want(PieceKind::Archive, "big.bin", format!("{}/big.bin", stand_in.address()), b"more than ten bytes");
    let refused = fetch.take(&big).unwrap_err();
    assert!(refused.contains("of their limit of") && refused.contains("CARAVAN_ENGINE_COPIES_LIMIT_GIB"), "{refused}");
    assert_eq!(store.used(), 0);
    fetch.take(&want(PieceKind::Archive, "small.bin", format!("{}/small.bin", stand_in.address()), b"ten bytes!")).unwrap();
    assert_eq!(store.used(), 10, "negative: what fits is kept");
}

#[test]
fn a_length_said_past_the_limit_is_refused_in_sizes_a_person_reads() {
    let folder = TestFolder::new("copies-words");
    let store = CopyStore::new(folder.path.clone(), None, 1536 << 10);
    let job = CopyJobMemory::default();
    let http = HttpClient::new();
    let fetch = CopyFetch { http: &http, store: &store, job: &job };
    let stand_in = StandIn::serving(|_| b"HTTP/1.1 200 OK\r\nContent-Length: 4294967296\r\nConnection: close\r\n\r\n".to_vec());
    let huge = want(PieceKind::Archive, "huge.bin", format!("{}/huge.bin", stand_in.address()), b"huge");
    let words = "huge.bin was not fetched: it takes 4.0 GiB: the copies kept take 0 bytes of their limit of 1.5 MiB \
                 (CARAVAN_ENGINE_COPIES_LIMIT_GIB)";
    assert_eq!(fetch.take(&huge).unwrap_err(), words, "GiB from a GiB, MiB below it, bytes below a MiB");
    let roomy = CopyStore::new(folder.path.clone(), None, 1 << 62);
    let on_disk = CopyFetch { http: &http, store: &roomy, job: &job };
    let disk =
        StandIn::serving(|_| b"HTTP/1.1 200 OK\r\nContent-Length: 1152921504606846976\r\nConnection: close\r\n\r\n".to_vec());
    let vast = want(PieceKind::Archive, "vast.bin", format!("{}/vast.bin", disk.address()), b"vast");
    let refused = on_disk.take(&vast).unwrap_err();
    assert!(
        refused.starts_with("vast.bin was not fetched: it takes 1073741824.0 GiB and the disk of "),
        "under the limit, over the disk: {refused}"
    );
    assert!(disk.targets().len() == 1 && !roomy.piece(&sha256(b"vast")).exists(), "refused before its first byte, nothing kept");
    let tiny = CopyStore::new(folder.path.clone(), None, 1000);
    let exact = CopyFetch { http: &http, store: &tiny, job: &job };
    let mib = StandIn::serving(|_| b"HTTP/1.1 200 OK\r\nContent-Length: 1048576\r\nConnection: close\r\n\r\n".to_vec());
    let one = want(PieceKind::Archive, "one.bin", format!("{}/one.bin", mib.address()), b"one");
    let words = "one.bin was not fetched: it takes 1.0 MiB: the copies kept take 0 bytes of their limit of 1000 bytes \
                 (CARAVAN_ENGINE_COPIES_LIMIT_GIB)";
    assert_eq!(exact.take(&one).unwrap_err(), words, "a MiB is said as one, not in bytes");
}

#[test]
fn a_copy_serves_a_plan_only_at_its_pins() {
    let plan = plan(
        json!({"archive": {"url": "https://example.org/e.tar.gz", "sha256": sha256(b"release"), "version": "1"}}),
        json!([{"url": "https://example.org/f.bin", "sha256": sha256(b"file"), "name": "f.bin"}]),
    );
    let piece = |kind: PieceKind, name: &str, bytes: &[u8]| CopyPiece {
        kind,
        name: name.to_string(),
        url: None,
        sha256: sha256(bytes),
        bytes: bytes.len() as u64,
        facts: serde_json::Map::new(),
    };
    let copy = |pieces: Vec<CopyPiece>| CopyInventory::of(&plan, "MIT", pieces, "owner", 1);
    let (archive, file) = (piece(PieceKind::Archive, "e.tar.gz", b"release"), piece(PieceKind::Fetch, "f.bin", b"file"));
    assert!(copy(vec![archive.clone(), file.clone()]).serves(&plan), "the archive and the file at their pins");
    let other = piece(PieceKind::Archive, "e.tar.gz", b"another release");
    assert!(!copy(vec![other, file.clone()]).serves(&plan), "negative: an archive of another sum");
    assert!(!copy(vec![archive.clone()]).serves(&plan), "negative: the file beside the source missing");
    let misnamed = piece(PieceKind::Fetch, "e.tar.gz", b"release");
    assert!(!copy(vec![misnamed, file]).serves(&plan), "negative: the archive's sum, but not as the archive");
}

/// Writes `inventory`'s pieces as the store would keep them.
fn kept_pieces(store: &CopyStore, pieces: &[(&str, &[u8])]) -> Vec<CopyPiece> {
    pieces
        .iter()
        .map(|(name, bytes)| {
            let arrived = store.incoming().unwrap();
            std::fs::write(&arrived, bytes).unwrap();
            store.keep(&arrived, &sha256(bytes)).unwrap();
            CopyPiece {
                kind: PieceKind::Fetch,
                name: (*name).to_string(),
                url: Some(format!("https://example.org/{name}")),
                sha256: sha256(bytes),
                bytes: bytes.len() as u64,
                facts: serde_json::Map::new(),
            }
        })
        .collect()
}

#[test]
fn a_saved_copy_is_its_pieces_and_its_inventory_and_the_list_says_it_whole() {
    let folder = TestFolder::new("copies-saved");
    let app = app_with_copies(&folder);
    let stand_in = serving(&[("/e.tar.gz", b"the release"), ("/k.bin", b"kernels")]);
    let source =
        json!({"archive": {"url": format!("{}/e.tar.gz", stand_in.address()), "sha256": sha256(b"the release"), "version": "1"}});
    let fetch = json!([{"url": format!("{}/k.bin", stand_in.address()), "sha256": sha256(b"kernels"), "name": "k.bin"}]);
    let plan = plan(source, fetch);
    let copies = EngineCopies::of(&app);
    let store = copies.store();
    let wants = CopyWant::of(&plan);
    let kinds: Vec<PieceKind> = wants.iter().map(|want| want.kind).collect();
    assert_eq!((kinds, wants[0].name.as_str()), (vec![PieceKind::Archive, PieceKind::Fetch], "e.tar.gz"), "the install's order");
    let left = store.incoming().unwrap();
    std::fs::write(&left, b"a piece a job never finished").unwrap();
    app.engine_copies.begin("save", &plan.tag(), 1).unwrap();
    copies.saved(&store, &plan, &wants, ("MIT", "owner"), None).unwrap();
    assert!(!left.exists(), "what an earlier job left on its way in is cleared by the next");
    let inventory = store.inventory("sample", "1").unwrap().unwrap();
    assert_eq!((inventory.saved_by.as_str(), inventory.license.as_str(), inventory.bytes()), ("owner", "MIT", 18));
    assert_eq!(inventory.source, plan.source.json(), "the pins it was made of");
    let listed = copies.list().unwrap();
    let copy = &listed["copies"][0];
    assert_eq!((copy["state"].clone(), copy["missing"].clone(), copy["bytes"].clone()), (json!("partial"), json!([]), json!(18)));
    assert_eq!(copy["gap"], json!(CopyWheels::UNSAID), "#323: no machine said which wheels the version takes");
    assert_eq!((listed["store"]["usable"].clone(), listed["store"]["usedBytes"].clone()), (json!(true), json!(18)));
    assert_eq!(listed["store"]["limitBytes"], json!(100u64 << 30));
    let mut none = inventory.clone();
    none.wheels = CopyWheels::None("box: /e/engines/sample/1 holds no venv".to_string());
    store.write(&none).unwrap();
    let copy = copies.list().unwrap()["copies"][0].clone();
    assert_eq!((copy["state"].clone(), copy["gap"].clone()), (json!("whole"), Value::Null), "a version that takes no wheels");
    std::fs::remove_file(store.piece(&sha256(b"kernels"))).unwrap();
    let copy = copies.list().unwrap()["copies"][0].clone();
    assert_eq!(
        (copy["state"].clone(), copy["missing"].clone()),
        (json!("broken"), json!(["k.bin"])),
        "a piece gone is said, by its name"
    );
    std::fs::write(store.piece(&sha256(b"the release")), b"another size").unwrap();
    assert!(!store.holds(&sha256(b"the release"), 11), "a piece of another size than its inventory says is not held");
    let copy = copies.list().unwrap()["copies"][0].clone();
    assert_eq!(copy["missing"], json!(["e.tar.gz", "k.bin"]), "and said with the piece gone");
}

#[test]
fn what_each_package_would_be_copied_as_is_said_or_why_not() {
    let folder = TestFolder::new("copies-savable");
    let app = app_with_copies(&folder);
    let savable = EngineCopies::of(&app).list().unwrap()["savable"].clone();
    let pinned = PackageShelf::built_in().unwrap().plans()["basalt"].version().to_string();
    assert_eq!(
        (savable["basalt"]["savable"].clone(), savable["basalt"]["version"].clone()),
        (json!(true), json!(pinned)),
        "an archive, at the version its package pins"
    );
    assert_eq!(
        (savable["strata-ds"]["savable"].clone(), savable["strata-ds"]["machine"].clone(), savable["basalt"]["machine"].clone()),
        (json!(true), json!(true), json!(false)),
        "a repository's copy is a machine's scout's to make, an archive's the controller's"
    );
    for (id, facts) in PackageShelf::built_in().unwrap().facts() {
        let version = facts.plan.as_ref().map_or(Value::Null, |plan| json!(plan.version()));
        assert_eq!(savable[id.as_str()]["version"], version, "{id}: the version its package pins, or none");
        assert_eq!(savable[id.as_str()], EngineCopies::savable_of(&facts), "{id}: each package is said by one rule");
    }
    assert_eq!(
        (savable["whisper"]["version"].clone(), savable["whisper"]["savable"].clone(), savable["whisper"]["machine"].clone()),
        (json!("1.2.1"), json!(true), json!(true)),
        "pip, under MIT: a machine's scout gathers its wheels"
    );
    let sourceless = EngineCopies::savable_of(&CatalogBefore::source_of("whisper").shelf().facts()["whisper"]);
    assert_eq!(
        (sourceless["version"].clone(), sourceless["refused"]["why"].clone()),
        (Value::Null, json!("source")),
        "a package that says no source has nothing to copy"
    );
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let toml = format!(
        "format = 1\n\n[engine]\nid = \"closed-engine\"\n\n[words.name]\nen = \"Closed\"\n\n\
         [source.git]\nurl = \"https://example.org/closed.git\"\ntag = \"v1\"\ncommit = \"{commit}\"\n\n[license]\nspdx = \"LicenseRef-Closed\"\n"
    );
    let body = json!({"toml": toml, "link": {"url": "https://example.org/closed", "tag": "v1", "commit": commit}, "license": {"spdx": "LicenseRef-Closed", "version": "v1"}});
    app.admin.saving(|doc| EngineAdds::add(doc, &app.runners, &body, "owner", 1, IconGiven::Kept)).unwrap();
    let closed = EngineCopies::of(&app).list().unwrap()["savable"]["closed-engine"].clone();
    assert_eq!((closed["savable"].clone(), closed["refused"]["why"].clone()), (json!(false), json!("own")), "{closed}");
    let refused = EngineCopies::of(&app).save(&json!({"engine": "closed-engine"}), "owner").unwrap_err();
    assert_eq!(refused.status, 409);
    assert!(refused.message.contains("LicenseRef-Closed is the author's own licence"), "{}", refused.message);
}

#[test]
fn a_save_is_refused_in_words_before_its_job() {
    let folder = TestFolder::new("copies-refused");
    let app = app_with_copies(&folder);
    let copies = EngineCopies::of(&app);
    let refused = |body: Value| copies.save(&body, "owner").unwrap_err();
    assert_eq!((refused(json!({})).status, refused(json!({})).message), (400, "engine is required".to_string()));
    assert_eq!(refused(json!({"engine": "no-such"})).status, 404);
    let unpackaged = refused(json!({"engine": "custom"}));
    assert_eq!(unpackaged.status, 409, "an engine of the program, with no package: nothing to copy, not an unknown engine");
    assert!(unpackaged.message.contains("its package says no source"), "{}", unpackaged.message);
    let pinned = PackageShelf::built_in().unwrap().plans()["basalt"].version().to_string();
    let other = refused(json!({"engine": "basalt", "version": "0.3.2"}));
    assert_eq!(other.status, 409);
    assert!(other.message.starts_with(&format!("basalt's package pins {pinned}")), "{}", other.message);
    let repository = refused(json!({"engine": "strata-ds"}));
    assert_eq!(repository.status, 400, "{}", repository.message);
    let words = "hostId is required: a copy of a git source is made by a machine's scout";
    assert!(repository.message.starts_with(words), "{}", repository.message);
    assert_eq!(refused(json!({"engine": "strata-ds", "hostId": "ghost"})).status, 404, "a machine that never reported");
    assert!(app.engine_copies.status_since(0)["kind"].is_null(), "negative: no job began");
    let gone = TestFolder::new("copies-no-folder");
    let app = TestApp::over(&gone.path, &[]);
    let missing = EngineCopies::of(&app).save(&json!({"engine": "basalt"}), "owner").unwrap_err();
    assert_eq!(missing.status, 409);
    assert!(
        missing.message.contains("lies in the controller's data") || missing.message.contains("is not there"),
        "{}",
        missing.message
    );
    assert!(!gone.path.join("data/engines").exists(), "negative: the folder is not made in the data");
}

#[test]
fn a_check_writes_its_verdict_and_a_removal_waits_for_no_job() {
    let folder = TestFolder::new("copies-check");
    let app = app_with_copies(&folder);
    let copies = EngineCopies::of(&app);
    let store = copies.store();
    let plan = plan(
        json!({"archive": {"url": "https://example.org/e.tar.gz", "sha256": sha256(b"release"), "version": "1"}}),
        json!([]),
    );
    let pieces = kept_pieces(&store, &[("e.tar.gz", b"release")]);
    store.write(&CopyInventory::of(&plan, "MIT", pieces, "owner", 1)).unwrap();
    let asked = json!({"engine": "sample", "version": "1"});
    copies.check(&asked).unwrap();
    let status = ended(&app);
    assert_eq!((status["ok"].clone(), status["kind"].clone()), (json!(true), json!("check")), "{status}");
    assert_eq!(copies.status("").unwrap(), status, "the route says the job as it is");
    let read_on = copies.status("1").unwrap()["lines"].as_array().map(Vec::len);
    assert_eq!(read_on, status["lines"].as_array().map(|lines| lines.len() - 1), "read on from the line the reader stands at");
    assert_eq!(copies.status("x").unwrap_err().status, 400);
    let checked = store.inventory("sample", "1").unwrap().unwrap().checked;
    assert_eq!((checked.how, checked.broken), ("checked", None));
    let mut sized = kept_pieces(&store, &[("e.tar.gz", b"release")]);
    sized[0].bytes = 99;
    store.write(&CopyInventory::of(&plan, "MIT", sized, "owner", 1)).unwrap();
    copies.check(&asked).unwrap();
    let status = ended(&app);
    let words = json!("sample@1 is not whole: e.tar.gz: 7 bytes, the inventory says 99");
    assert_eq!(status["error"], words, "a piece of its hash but not of the size its inventory says is not whole");
    store.write(&CopyInventory::of(&plan, "MIT", kept_pieces(&store, &[("e.tar.gz", b"release")]), "owner", 1)).unwrap();
    std::fs::write(store.piece(&sha256(b"release")), b"rot").unwrap();
    copies.check(&asked).unwrap();
    let status = ended(&app);
    assert_eq!(status["ok"], json!(false));
    assert!(status["error"].as_str().unwrap().starts_with("sample@1 is not whole: e.tar.gz: its SHA-256 is"), "{status}");
    let broken = store.inventory("sample", "1").unwrap().unwrap().checked.broken;
    assert!(broken.is_some_and(|why| why.starts_with("e.tar.gz: its SHA-256 is")), "the verdict is kept");
    app.engine_copies.begin("save", "other@1", 2).unwrap();
    assert_eq!(copies.delete(&asked).unwrap_err().status, 409, "a removal waits for no job: it is refused");
    app.engine_copies.end(Ok(()), 3);
    let removed = copies.delete(&asked).unwrap();
    assert_eq!((removed["freedBytes"].clone(), removed["kept"].clone()), (json!(3), Value::Null));
    assert_eq!(copies.delete(&asked).unwrap_err().status, 404);
    assert_eq!(copies.check(&asked).unwrap_err().status, 404);
    assert_eq!(copies.delete(&json!({"engine": "sample"})).unwrap_err().status, 400);
    assert!(!Path::new(&store.piece(&sha256(b"release"))).exists(), "its piece went with it");
}

/// A stand-in of a machine's scout that made one snapshot: `said` is the SHA-256 it says of it, `bytes` what it hands; its job ends at
/// once, with `rc`.
fn scout_that_made(bytes: &[u8], said: &str, rc: i64) -> StandIn {
    scout_saying(bytes, said, rc, &Value::Null)
}

/// The same, and what it says of the version's wheels (#323): `Value::Null`, as a scout older than 2.67.0 says nothing of them.
fn scout_saying(bytes: &[u8], said: &str, rc: i64, wheels: &Value) -> StandIn {
    let commit = "c".repeat(40);
    let pieces = json!([{"kind": "git", "name": "source.tar.gz", "sha256": said, "bytes": bytes.len(), "commit": commit}]);
    let status = json!({"running": false, "done": true, "rc": rc, "error": if rc == 0 { "" } else { "git said no" },
        "lines": ["made the pieces"], "next": 1, "pieces": if rc == 0 { pieces } else { Value::Null }, "wheels": wheels});
    let row = |path: &str, body: Vec<u8>| (path.to_string(), "200 OK".to_string(), String::new(), body);
    StandIn::table(vec![
        row("/api/engines/copy-status", status.to_string().into_bytes()),
        row("/api/engines/copy-piece?name=source.tar.gz", bytes.to_vec()),
        row("/api/engines/copy-done", b"{\"ok\": true}".to_vec()),
        row("/api/engines/copy", b"{\"running\": true}".to_vec()),
    ])
}

fn with_scout(app: &App, address: &str, version: &str) {
    let host = json!({"id": "box", "agentUrl": address, "scoutVersion": version});
    app.admin.change(|doc| crate::store::topology::Topology::of(doc).hosts().insert("box".to_string(), host));
}

/// The pieces a scout makes (#225, part 2): asked for, followed, taken by the sum and the size it said, and its folder let go; the
/// copy then serves an install of its plan, and its piece is handed out by its sum alone.
#[test]
fn a_scout_s_pieces_are_asked_for_followed_and_taken_by_the_sum_it_said() {
    let folder = TestFolder::new("copies-scout");
    let app = app_with_copies(&folder);
    let scout = scout_that_made(b"snapshot", &sha256(b"snapshot"), 0);
    with_scout(&app, scout.address(), "2.60.0");
    let commit = "c".repeat(40);
    let plan = plan(json!({"git": {"url": "https://example.org/e.git", "tag": "v1", "commit": commit}}), json!([]));
    let copies = EngineCopies::of(&app);
    let store = copies.store();
    app.engine_copies.begin("save", &plan.tag(), 1).unwrap();
    copies.saved(&store, &plan, &CopyWant::of(&plan), ("MIT", "owner"), Some("box")).unwrap();
    let inventory = store.inventory("sample", "v1").unwrap().unwrap();
    let [piece] = inventory.pieces.as_slice() else { panic!("{:?}", inventory.pieces) };
    assert_eq!((piece.kind, piece.url.as_deref(), piece.bytes), (PieceKind::Git, Some("https://example.org/e.git"), 8));
    assert_eq!((piece.facts["commit"].clone(), piece.facts["madeOn"].clone()), (json!(commit), json!("box")));
    let lines = app.engine_copies.status_since(0)["lines"].clone();
    assert!(lines.as_array().unwrap().contains(&json!("box: made the pieces")), "the scout's lines, by its machine: {lines}");
    let asked = scout.targets();
    assert_eq!(asked.first().map(String::as_str), Some("/api/engines/copy"), "{asked:?}");
    assert!(asked.contains(&"/api/engines/copy-done".to_string()), "its folder let go: {asked:?}");
    assert!(copies.serving(&plan).is_some(), "the copy serves an install of its plan");
    let (file, name) = copies.piece(&sha256(b"snapshot")).unwrap();
    assert_eq!((std::fs::read(file).unwrap(), name.as_str()), (b"snapshot".to_vec(), "source.tar.gz"));
    assert_eq!(copies.piece(&"0".repeat(64)).unwrap_err().status, 404, "a sum no copy names");
    assert_eq!(copies.piece("../sha256").unwrap_err().status, 400);
}

/// Issue #323: what a scout says of the version's wheels is the copy's, its words of a machine under the machine's name; a scout that
/// says nothing of them leaves the copy to say what its pieces say, and one said otherwise than the controller reads refuses the copy.
#[test]
fn what_a_scout_says_of_the_wheels_is_the_copy_s_and_one_it_cannot_read_saves_nothing() {
    let commit = "c".repeat(40);
    let plan = plan(json!({"git": {"url": "https://example.org/e.git", "tag": "v1", "commit": commit}}), json!([]));
    let why = "sample@v1 is not installed whole on this machine, and its source is no pip packages";
    for (said, kept) in [
        (json!({"state": "unsaid", "why": why}), Some(CopyWheels::Unsaid(format!("box: {why}")))),
        (json!({"state": "none", "why": "it holds no venv"}), Some(CopyWheels::None("box: it holds no venv".to_string()))),
        (Value::Null, Some(CopyWheels::Unsaid(CopyWheels::UNSAID.to_string()))),
        (json!({"state": "held", "left": []}), None),
        (json!({"state": "kept"}), None),
    ] {
        let folder = TestFolder::new("copies-scout-wheels");
        let app = app_with_copies(&folder);
        let scout = scout_saying(b"snapshot", &sha256(b"snapshot"), 0, &said);
        with_scout(&app, scout.address(), "2.67.0");
        let copies = EngineCopies::of(&app);
        let store = copies.store();
        app.engine_copies.begin("save", &plan.tag(), 1).unwrap();
        let saved = copies.saved(&store, &plan, &CopyWant::of(&plan), ("MIT", "owner"), Some("box"));
        let inventory = store.inventory("sample", "v1").unwrap();
        match kept {
            Some(wheels) => assert_eq!((saved, inventory.map(|copy| copy.wheels)), (Ok(()), Some(wheels)), "{said}"),
            None => assert!(saved.is_err() && inventory.is_none(), "negative: {said} saves nothing: {saved:?}"),
        }
    }
}

/// A save that names a machine: the machine is held to its scout before the job, and the job asks that machine's scout.
#[test]
fn a_save_asks_the_scout_of_the_machine_it_names() {
    let folder = TestFolder::new("copies-save-scout");
    let app = app_with_copies(&folder);
    let scout = scout_that_made(b"snapshot", &sha256(b"snapshot"), 0);
    with_scout(&app, scout.address(), "2.60.0");
    let commit = "c".repeat(40);
    let toml = format!(
        "format = 1\n\n[engine]\nid = \"open-engine\"\n\n[words.name]\nen = \"Open\"\n\n\
         [source.git]\nurl = \"https://example.org/open.git\"\ntag = \"v1\"\ncommit = \"{commit}\"\n\n[license]\nspdx = \"MIT\"\n"
    );
    let body = json!({"toml": toml, "link": {"url": "https://example.org/open", "tag": "v1", "commit": commit}, "license": {"spdx": "MIT", "version": "v1"}});
    app.admin.saving(|doc| EngineAdds::add(doc, &app.runners, &body, "owner", 1, IconGiven::Kept)).unwrap();
    let begun = EngineCopies::of(&app).save(&json!({"engine": "open-engine", "hostId": "box"}), "owner").unwrap();
    assert_eq!((begun["kind"].clone(), begun["tag"].clone()), (json!("save"), json!("open-engine@v1")));
    let status = ended(&app);
    assert_eq!(status["ok"], json!(true), "{status}");
    let inventory = EngineCopies::of(&app).store().inventory("open-engine", "v1").unwrap().unwrap();
    let made_on: Vec<Value> = inventory.pieces.iter().map(|piece| piece.facts["madeOn"].clone()).collect();
    assert_eq!(
        (inventory.saved_by.as_str(), made_on),
        ("owner", vec![json!("box")]),
        "made on the machine named, saved by the account"
    );
}

/// A scout's job looked at before it began says neither running nor done: it is looked at again, not taken for ended.
#[test]
fn a_scout_s_job_that_has_not_begun_is_looked_at_again_until_it_ends() {
    let folder = TestFolder::new("copies-scout-late");
    let app = app_with_copies(&folder);
    let commit = "c".repeat(40);
    let pieces = json!([{"kind": "git", "name": "source.tar.gz", "sha256": sha256(b"snapshot"), "bytes": 8, "commit": commit}]);
    let idle = json!({"running": false, "done": false, "kind": null, "lines": [], "next": 0});
    let done =
        json!({"running": false, "done": true, "rc": 0, "error": "", "lines": ["made the pieces"], "next": 1, "pieces": pieces});
    let looks = std::sync::atomic::AtomicUsize::new(0);
    let scout = StandIn::serving(move |head| {
        let target = head.split_whitespace().nth(1).unwrap_or_default();
        let body = if target.starts_with("/api/engines/copy-status") {
            let first = looks.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0;
            (if first { &idle } else { &done }).to_string().into_bytes()
        } else if target.starts_with("/api/engines/copy-piece") {
            b"snapshot".to_vec()
        } else {
            b"{\"ok\": true, \"running\": true}".to_vec()
        };
        StandIn::answer("200 OK", "", &body)
    });
    with_scout(&app, scout.address(), "2.60.0");
    let plan = plan(json!({"git": {"url": "https://example.org/e.git", "tag": "v1", "commit": commit}}), json!([]));
    let copies = EngineCopies::of(&app);
    app.engine_copies.begin("save", &plan.tag(), 1).unwrap();
    copies.saved(&copies.store(), &plan, &CopyWant::of(&plan), ("MIT", "owner"), Some("box")).unwrap();
    let looked: Vec<String> =
        scout.targets().into_iter().filter(|target| target.starts_with("/api/engines/copy-status")).collect();
    assert_eq!(
        looked,
        ["/api/engines/copy-status?since=0", "/api/engines/copy-status?since=0"],
        "looked at again from where it stood"
    );
    assert!(copies.store().inventory("sample", "v1").unwrap().is_some(), "and its pieces taken once it ended");
}

#[test]
fn a_scout_s_piece_of_another_sum_or_a_job_that_failed_keeps_nothing() {
    let folder = TestFolder::new("copies-scout-wrong");
    let app = app_with_copies(&folder);
    let plan = plan(json!({"git": {"url": "https://example.org/e.git", "tag": "v1", "commit": "c".repeat(40)}}), json!([]));
    let copies = EngineCopies::of(&app);
    let store = copies.store();
    let liar = scout_that_made(b"snapshot", &sha256(b"another snapshot"), 0);
    with_scout(&app, liar.address(), "2.60.0");
    let refused = copies.saved(&store, &plan, &[], ("MIT", "owner"), Some("box")).unwrap_err();
    assert!(refused.starts_with("source.tar.gz was not taken from the scout: 8 bytes of SHA-256"), "{refused}");
    assert_eq!((store.used(), store.inventory("sample", "v1").unwrap()), (0, None), "nothing kept, no inventory");
    let failed = scout_that_made(b"snapshot", &sha256(b"snapshot"), 1);
    with_scout(&app, failed.address(), "2.60.0");
    assert_eq!(
        copies.saved(&store, &plan, &[], ("MIT", "owner"), Some("box")).unwrap_err(),
        "box did not make the pieces: git said no"
    );
    with_scout(&app, failed.address(), "2.59.0");
    let old = copies.save(&json!({"engine": "strata-ds", "hostId": "box"}), "owner").unwrap_err();
    assert_eq!((old.status, old.message.contains("update the scout to 2.60.0")), (409, true), "{}", old.message);
}
