//! The feeds' cases (issue #226): whose a comment is and who may change it, what is kept and how, what is refused and in what words, and
//! what an engine's removal leaves.

use super::subject::SubjectKind;
use super::*;
use crate::domain::engine_catalog::EngineCatalog;
use crate::domain::engine_icon::IconGiven;
use crate::domain::runner::RunnerDefaults;
use crate::web::access::{Access, RouteAccess};
use rules::Coerce;

fn registry() -> RunnerRegistry {
    RunnerRegistry::new(&RunnerDefaults { models_dir: "/models".into(), home: "/home/test".into() }).unwrap()
}

/// Ids drawn in turn, 1, 2, 3 …, four bytes each: the id of each new comment is known before it is made (`cmt-00000001` …).
fn draws() -> impl FnMut() -> Option<Vec<u8>> {
    let mut next = 0u32;
    move || {
        next += 1;
        Some(next.to_be_bytes().to_vec())
    }
}

fn llama() -> Subject {
    Subject::of("engine", "llama-server").unwrap()
}

/// An admin.
fn owner() -> Reader {
    Reader::new("owner".into(), true, true)
}

/// An account that writes and is no admin: a role the caravan does not have yet, and the one the author's rule is for.
fn writer(name: &str) -> Reader {
    Reader::new(name.into(), false, true)
}

/// A read-only account.
fn viewer(name: &str) -> Reader {
    Reader::new(name.into(), false, false)
}

const FIRST: &str = "cmt-00000001";

fn first() -> Value {
    json!({"comment": FIRST})
}

#[test]
fn a_comment_is_its_session_s_account_s_and_a_feed_reads_oldest_first() {
    let (registry, mut doc, mut draw) = (registry(), Document::new(), draws());
    let body = json!({"kind": "engine", "subject": "llama-server", "text": "  Starts\r\nfast  ", "author": "mallory"});
    let added = CommentFeeds::add(&mut doc, &registry, &llama(), &writer("alice"), &body, 100, &mut draw).unwrap();
    assert_eq!(added["comment"], FIRST);
    assert_eq!((added["known"].clone(), added["mayAdd"].clone()), (json!(true), json!(true)), "an add answers the feed whole");
    assert_eq!(
        added["comments"][0],
        json!({"id": FIRST, "author": "alice", "createdAt": 100, "text": "Starts\nfast", "pinned": false, "mayChange": true}),
        "the author is the reader the session names, never the body's word; the words as every owner text keeps them"
    );
    CommentFeeds::add(&mut doc, &registry, &llama(), &owner(), &json!({"text": "Second", "version": "b4567"}), 200, &mut draw)
        .unwrap();
    let read = CommentFeeds::answer(&doc, &registry, &llama(), &writer("bob")).unwrap();
    assert_eq!((read["kind"].clone(), read["subject"].clone()), (json!("engine"), json!("llama-server")));
    assert_eq!((read["known"].clone(), read["mayAdd"].clone()), (json!(true), json!(true)));
    let ids: Vec<Value> = read["comments"].as_array().unwrap().iter().map(|comment| comment["id"].clone()).collect();
    assert_eq!(ids, [json!(FIRST), json!("cmt-00000002")], "oldest first");
    assert_eq!(read["comments"][1]["version"], "b4567");
    assert!(read["comments"][0].get("editedAt").is_none(), "negative: never edited, no moment of an edit");
    assert!(read["comments"][0].get("version").is_none(), "negative: a label not said is no key, not an empty text");
    assert_eq!(read["comments"][0]["mayChange"], false, "negative: bob is neither its author nor an admin");
    assert_eq!(read["limits"], json!({"text": 4000, "label": 80, "comments": 100}));
    assert!(read.get("comment").is_none(), "negative: a reading touched no comment");
    let kept = &doc["comments"]["engine"]["llama-server"][0];
    assert_eq!(kept["author"], "alice");
    assert!(kept.get("mayChange").is_none(), "negative: what a reader may do is told, never kept");
}

#[test]
fn only_its_author_or_an_admin_changes_a_comment_and_a_read_only_account_writes_none() {
    let (registry, mut doc, mut draw) = (registry(), Document::new(), draws());
    CommentFeeds::add(&mut doc, &registry, &llama(), &writer("alice"), &json!({"text": "Mine"}), 100, &mut draw).unwrap();
    let before = doc.clone();
    let refused =
        CommentFeeds::edit(&mut doc, &registry, &llama(), &writer("bob"), &json!({"comment": FIRST, "text": "His"}), 200);
    let refused = refused.unwrap_err();
    assert_eq!(refused.status, 403);
    assert_eq!(refused.message, "only its author or an admin may change a comment: cmt-00000001 is \"alice\"'s");
    let pin = json!({"comment": FIRST, "pinned": true});
    assert_eq!(CommentFeeds::pin(&mut doc, &registry, &llama(), &writer("bob"), &pin).unwrap_err().status, 403);
    assert_eq!(CommentFeeds::remove(&mut doc, &registry, &llama(), &writer("bob"), &first()).unwrap_err().status, 403);
    // A read-only account changes not even what it wrote before it was made one, and adds nothing.
    let refused =
        CommentFeeds::edit(&mut doc, &registry, &llama(), &viewer("alice"), &json!({"comment": FIRST, "text": "x"}), 200);
    assert_eq!(refused.unwrap_err().message, "a read-only account changes no comments");
    let refused = CommentFeeds::add(&mut doc, &registry, &llama(), &viewer("carol"), &json!({"text": "x"}), 200, &mut draw);
    assert_eq!(refused.unwrap_err().status, 403);
    assert_eq!(doc, before, "negative: a refused change changes nothing");
    // What each may do, as the feed tells it.
    let may =
        |reader: &Reader| CommentFeeds::answer(&doc, &registry, &llama(), reader).unwrap()["comments"][0]["mayChange"].clone();
    assert_eq!([may(&writer("alice")), may(&owner()), may(&writer("bob")), may(&viewer("alice"))], [true, true, false, false]);
    let said = CommentFeeds::answer(&doc, &registry, &llama(), &viewer("carol")).unwrap();
    assert_eq!(said["mayAdd"], false, "negative: a read-only account is told it may not add");
    // Its author edits it; an admin pins it and takes it away.
    let edited =
        CommentFeeds::edit(&mut doc, &registry, &llama(), &writer("alice"), &json!({"comment": FIRST, "text": "Mine!"}), 300);
    assert_eq!(edited.unwrap()["comments"][0]["text"], "Mine!");
    assert_eq!(CommentFeeds::pin(&mut doc, &registry, &llama(), &owner(), &pin).unwrap()["comments"][0]["pinned"], true);
    let gone = CommentFeeds::remove(&mut doc, &registry, &llama(), &owner(), &first()).unwrap();
    assert_eq!((gone["comment"].clone(), gone["comments"].clone()), (json!(FIRST), json!([])));
}

#[test]
fn an_edit_keeps_what_it_does_not_say_and_says_when_only_when_it_changed_something() {
    let (registry, mut doc, mut draw) = (registry(), Document::new(), draws());
    let body = json!({"text": "Fast", "version": "b4567", "machine": " hotel "});
    CommentFeeds::add(&mut doc, &registry, &llama(), &writer("alice"), &body, 100, &mut draw).unwrap();
    let edit = |doc: &mut Document, body: Value, now: i64| {
        CommentFeeds::edit(doc, &registry, &llama(), &writer("alice"), &body, now).map(|said| said["comments"][0].clone())
    };
    let said = edit(&mut doc, json!({"comment": FIRST, "machine": ""}), 200).unwrap();
    assert_eq!(
        said,
        json!({"id": FIRST, "author": "alice", "createdAt": 100, "editedAt": 200, "text": "Fast", "version": "b4567", "pinned": false, "mayChange": true})
    );
    let said = edit(&mut doc, json!({"comment": FIRST, "text": "Fast", "version": null}), 300).unwrap();
    assert_eq!(said["editedAt"], 200, "negative: the same words and labels are no edit, and say no new moment");
    let said = edit(&mut doc, json!({"comment": FIRST, "version": "b4600", "machine": "Charlie"}), 400).unwrap();
    assert_eq!(
        (said["version"].clone(), said["machine"].clone(), said["editedAt"].clone()),
        (json!("b4600"), json!("Charlie"), json!(400))
    );
    let pinned = CommentFeeds::pin(&mut doc, &registry, &llama(), &writer("alice"), &json!({"comment": FIRST, "pinned": true}));
    assert_eq!(pinned.unwrap()["comments"][0]["editedAt"], 400, "negative: a pin is no edit");
    let before = doc.clone();
    assert_eq!(edit(&mut doc, first(), 500).unwrap_err().message, "an edit says what it changes: text, version or machine");
    assert_eq!(
        edit(&mut doc, json!({"comment": FIRST, "text": " \r\n "}), 500).unwrap_err().message,
        "a comment needs words: its text is empty"
    );
    let unpin = json!({"comment": FIRST, "pinned": "no"});
    assert_eq!(
        CommentFeeds::pin(&mut doc, &registry, &llama(), &owner(), &unpin).unwrap_err().message,
        "pinned must be true or false"
    );
    let missing = edit(&mut doc, json!({"comment": "cmt-0000000f", "text": "x"}), 500).unwrap_err();
    assert_eq!((missing.status, missing.message), (404, "no comment cmt-0000000f on engine \"llama-server\"".to_string()));
    let bad = edit(&mut doc, json!({"comment": "c22001", "text": "x"}), 500).unwrap_err();
    assert!(bad.message.starts_with("comment must be a comment's id"), "{}", bad.message);
    assert_eq!(doc, before, "negative: a refused edit changes nothing");
}

#[test]
fn words_and_labels_are_read_by_one_rule_and_refused_in_words() {
    let (registry, mut doc, mut draw) = (registry(), Document::new(), draws());
    let mut add = |body: Value| CommentFeeds::add(&mut doc, &registry, &llama(), &owner(), &body, 100, &mut draw);
    let longest = "я".repeat(Comment::LIMIT);
    assert_eq!(
        add(json!({"text": longest})).unwrap()["comments"][0]["text"],
        json!(longest),
        "the limit counts letters, not bytes"
    );
    let refused = add(json!({"text": "я".repeat(Comment::LIMIT + 1)})).unwrap_err();
    assert_eq!(refused.message, "a comment is at most 4000 characters, this one has 4001");
    for text in [json!(1), json!(["a"]), Value::Null] {
        assert_eq!(add(json!({"text": text})).unwrap_err().message, "text must be the comment's words", "{text}");
    }
    assert_eq!(add(json!({})).unwrap_err().message, "text must be the comment's words");
    let refused = add(json!({"text": "x", "version": "v".repeat(CommentLabels::LIMIT + 1)})).unwrap_err();
    assert_eq!(refused.message, "version must be one line of at most 80 characters");
    assert_eq!(
        add(json!({"text": "x", "machine": "hotel\nsierra"})).unwrap_err().message,
        "machine must be one line of at most 80 characters"
    );
    assert_eq!(add(json!({"text": "x", "machine": 5})).unwrap_err().message, "machine must be text");
    let said = add(json!({"text": "x", "version": "v".repeat(CommentLabels::LIMIT), "machine": "  proton  "})).unwrap();
    assert_eq!(said["comments"][1]["machine"], "proton");
    assert_eq!(
        doc["comments"]["engine"]["llama-server"].as_array().unwrap().len(),
        2,
        "negative: no refused body left a comment"
    );
}

#[test]
fn comments_outlive_their_engine_s_removal_and_come_back_with_it() {
    let (registry, mut doc, mut draw) = (registry(), Document::new(), draws());
    EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex"}), IconGiven::Kept).unwrap();
    let vortex = Subject::of("engine", "vortex").unwrap();
    let body = json!({"text": "Builds with CUDA 13", "version": "v2"});
    CommentFeeds::add(&mut doc, &registry, &vortex, &writer("alice"), &body, 100, &mut draw).unwrap();
    CommentFeeds::pin(&mut doc, &registry, &vortex, &owner(), &json!({"comment": FIRST, "pinned": true})).unwrap();
    let kept = doc["comments"].clone();
    EngineCatalog::remove(&mut doc, &registry, "vortex").unwrap();
    assert_eq!(doc["comments"], kept, "the catalog's removal touches no comment");
    let read = CommentFeeds::answer(&doc, &registry, &vortex, &writer("bob")).unwrap();
    assert_eq!((read["known"].clone(), read["mayAdd"].clone()), (json!(false), json!(false)), "the feed says its engine is gone");
    assert_eq!(read["comments"][0]["text"], "Builds with CUDA 13", "and still reads what was said about it");
    let refused = CommentFeeds::add(&mut doc, &registry, &vortex, &owner(), &json!({"text": "x"}), 200, &mut draw).unwrap_err();
    assert_eq!(
        (refused.status, refused.message),
        (404, "no engine \"vortex\" in the caravan: a comment goes to one it knows".to_string())
    );
    let edit = json!({"comment": FIRST, "text": "Builds with CUDA 13.1"});
    CommentFeeds::edit(&mut doc, &registry, &vortex, &writer("alice"), &edit, 300).unwrap();
    EngineCatalog::put(&mut doc, &registry, &json!({"id": "vortex", "name": "Vortex again"}), IconGiven::Kept).unwrap();
    let read = CommentFeeds::answer(&doc, &registry, &vortex, &writer("alice")).unwrap();
    assert_eq!((read["known"].clone(), read["mayAdd"].clone()), (json!(true), json!(true)));
    let comment = &read["comments"][0];
    assert_eq!(
        (comment["text"].clone(), comment["pinned"].clone(), comment["editedAt"].clone()),
        (json!("Builds with CUDA 13.1"), json!(true), json!(300))
    );
    // A registered engine cannot leave the catalog, and the attempt touches its feed no more than a removal does.
    CommentFeeds::add(&mut doc, &registry, &llama(), &owner(), &json!({"text": "Fast"}), 400, &mut draw).unwrap();
    let kept = doc["comments"].clone();
    assert!(EngineCatalog::remove(&mut doc, &registry, "llama-server").is_err());
    assert_eq!(doc["comments"], kept);
}

#[test]
fn a_subject_is_read_by_its_kind_s_rule_and_one_the_caravan_does_not_know_is_said_so() {
    let (registry, mut doc, mut draw) = (registry(), Document::new(), draws());
    assert_eq!(SubjectKind::of(" engine ").unwrap(), SubjectKind::Engine);
    assert_eq!(Subject::of("", "vllm").unwrap_err().message, "kind is required: one of engine");
    assert_eq!(Subject::of("model", "vllm").unwrap_err().message, "kind \"model\" is no kind of subject: one of engine");
    let long = "x".repeat(81);
    for bad in ["", "Llama-Server", "a b", "a/b", long.as_str()] {
        let refused = Subject::of("engine", bad).unwrap_err();
        assert!(refused.message.starts_with("subject is no engine id: "), "{bad}: {}", refused.message);
    }
    assert_eq!(Subject::asked(&json!({"kind": "engine", "subject": "vllm"})).unwrap().id(), "vllm");
    assert!(Subject::asked(&json!({"kind": "engine", "subject": 5})).is_err(), "negative: a subject that is no text names none");
    assert!(Subject::asked(&json!({"kind": ["engine"], "subject": "vllm"})).is_err(), "negative: nor does a kind");
    let nope = Subject::of("engine", "nope").unwrap();
    let read = CommentFeeds::answer(&doc, &registry, &nope, &owner()).unwrap();
    assert_eq!(
        (read["known"].clone(), read["mayAdd"].clone(), read["comments"].clone()),
        (json!(false), json!(false), json!([])),
        "an id the caravan does not know reads as one, not as an engine nobody wrote about"
    );
    assert_eq!(
        CommentFeeds::add(&mut doc, &registry, &nope, &owner(), &json!({"text": "x"}), 1, &mut draw).unwrap_err().status,
        404
    );
    assert!(doc.is_empty(), "negative: a reading and a refused add leave no section behind");
}

#[test]
fn a_full_feed_refuses_a_new_comment_and_says_how_full_it_is() {
    let (registry, mut doc, mut draw) = (registry(), Document::new(), draws());
    for at in 0..CommentFeeds::MOST {
        CommentFeeds::add(&mut doc, &registry, &llama(), &owner(), &json!({"text": "x"}), at as i64, &mut draw).unwrap();
    }
    let read = CommentFeeds::answer(&doc, &registry, &llama(), &owner()).unwrap();
    assert_eq!((read["mayAdd"].clone(), read["comments"].as_array().unwrap().len()), (json!(false), CommentFeeds::MOST));
    let before = doc.clone();
    let refused = CommentFeeds::add(&mut doc, &registry, &llama(), &owner(), &json!({"text": "x"}), 1000, &mut draw).unwrap_err();
    assert_eq!(refused.status, 409);
    assert_eq!(refused.message, "engine \"llama-server\" keeps 100 comments, the most a feed holds: take one away first");
    assert_eq!(doc, before);
    let freed = CommentFeeds::remove(&mut doc, &registry, &llama(), &owner(), &first()).unwrap();
    assert_eq!(freed["mayAdd"], true);
}

#[test]
fn a_taken_id_is_drawn_again_and_no_randomness_makes_no_comment() {
    let (registry, mut doc) = (registry(), Document::new());
    let mut same = || Some(vec![0xab, 0xcd, 0xef, 0x01]);
    let add = |doc: &mut Document, draw: &mut dyn FnMut() -> Option<Vec<u8>>| {
        CommentFeeds::add(doc, &registry, &llama(), &owner(), &json!({"text": "x"}), 1, draw)
    };
    assert_eq!(add(&mut doc, &mut same).unwrap()["comment"], "cmt-abcdef01");
    let mut turns = vec![Some(vec![0xab, 0xcd, 0xef, 0x01]), Some(vec![0, 0, 0, 7])].into_iter();
    let mut taken_then_free = move || turns.next().flatten();
    assert_eq!(add(&mut doc, &mut taken_then_free).unwrap()["comment"], "cmt-00000007", "a taken id is drawn again");
    let before = doc.clone();
    let refused = add(&mut doc, &mut same).unwrap_err();
    assert_eq!((refused.status, refused.message), (500, "no free id for a new comment".to_string()));
    let refused = add(&mut doc, &mut || None).unwrap_err();
    assert_eq!((refused.status, refused.message), (500, "the system gave no randomness for a new comment's id".to_string()));
    assert_eq!(add(&mut doc, &mut || Some(vec![1, 2, 3])).unwrap_err().status, 500, "negative: three bytes make no id");
    assert_eq!(doc, before);
    assert_eq!(CommentId::fresh(&[0, 0, 0, 1, 9]).as_deref(), Some(FIRST));
    assert!(CommentId::is_one("cmt-abcdef01"));
    for said in ["cmt-ABCDEF01", "cmt-abcdef0", "cmt-abcdef012", "cmt-abcdefg1", "c3f9a02b1", "abcdef01"] {
        assert!(!CommentId::is_one(said), "{said}");
    }
}

#[test]
fn a_feed_this_version_cannot_read_refuses_every_reading_and_is_never_rewritten() {
    let registry = registry();
    let good = json!({"id": FIRST, "author": "alice", "createdAt": 1, "text": "ok", "pinned": false});
    let with = |key: &str, value: Value| {
        let mut comment = good.clone();
        Coerce::put(&mut comment, key, value);
        json!({"engine": {"llama-server": [comment]}})
    };
    let mut cases = vec![
        ("the section is no map", json!([])),
        ("its kind is no map", json!({"engine": []})),
        ("the feed is no list", json!({"engine": {"llama-server": {}}})),
        ("a comment is no map", json!({"engine": {"llama-server": ["ok"]}})),
        ("a field this version does not know", with("likes", json!(3))),
        ("an id of a cell", with("id", json!("c22001"))),
        ("no author", with("author", json!(""))),
        ("a moment that is not whole", with("createdAt", json!(1.5))),
        ("an edit's moment that is not whole", with("editedAt", json!("today"))),
        ("words with edges", with("text", json!(" ok "))),
        ("a carriage return", with("text", json!("o\rk"))),
        ("no words", with("text", json!(""))),
        ("too many words", with("text", json!("x".repeat(Comment::LIMIT + 1)))),
        ("a pin that is no flag", with("pinned", json!("yes"))),
        ("a label with edges", with("version", json!(" v1 "))),
        ("an empty label", with("machine", json!(""))),
        ("one id twice", json!({"engine": {"llama-server": [good, good]}})),
    ];
    let mut no_id = good.clone();
    Coerce::take(&mut no_id, "id");
    cases.push(("no id", json!({"engine": {"llama-server": [no_id]}})));
    for (case, section) in cases {
        let mut doc = Document::new();
        doc.insert("comments".into(), section);
        let before = doc.clone();
        let refused = CommentFeeds::answer(&doc, &registry, &llama(), &owner()).unwrap_err();
        assert_eq!(refused.status, 500, "{case}");
        assert!(
            refused.message.starts_with("the comments kept on engine \"llama-server\" cannot be read: "),
            "{case}: {}",
            refused.message
        );
        assert!(
            CommentFeeds::add(&mut doc, &registry, &llama(), &owner(), &json!({"text": "x"}), 2, &mut draws()).is_err(),
            "{case}"
        );
        assert!(
            CommentFeeds::edit(&mut doc, &registry, &llama(), &owner(), &json!({"comment": FIRST, "text": "x"}), 2).is_err(),
            "{case}"
        );
        assert!(
            CommentFeeds::pin(&mut doc, &registry, &llama(), &owner(), &json!({"comment": FIRST, "pinned": true})).is_err(),
            "{case}"
        );
        assert!(CommentFeeds::remove(&mut doc, &registry, &llama(), &owner(), &first()).is_err(), "{case}");
        assert_eq!(doc, before, "{case}: nothing rewritten");
    }
    // One feed this version cannot read leaves the others readable: only the asked one is read.
    let mut doc = Document::new();
    doc.insert("comments".into(), json!({"engine": {"vllm": [{"id": "bad"}], "llama-server": [good]}}));
    assert_eq!(CommentFeeds::answer(&doc, &registry, &llama(), &owner()).unwrap()["comments"][0]["text"], "ok");
    assert!(CommentFeeds::answer(&doc, &registry, &Subject::of("engine", "vllm").unwrap(), &owner()).is_err());
}

/// Whether the caravan knows the subject is asked before a change is kept: a catalog that cannot be read refuses the change whole,
/// rather than keeping it and then failing to answer.
#[test]
fn a_catalog_that_cannot_be_read_refuses_a_change_before_it_is_kept() {
    let registry = registry();
    let vortex = Subject::of("engine", "vortex").unwrap();
    let comment = json!({"id": FIRST, "author": "alice", "createdAt": 1, "text": "ok", "pinned": false});
    let mut doc = Document::new();
    doc.insert("engineCatalog".into(), json!({"groups": [], "order": []}));
    doc.insert("comments".into(), json!({"engine": {"vortex": [comment]}}));
    let before = doc.clone();
    assert!(CommentFeeds::answer(&doc, &registry, &vortex, &owner()).is_err());
    assert!(CommentFeeds::edit(&mut doc, &registry, &vortex, &owner(), &json!({"comment": FIRST, "text": "new"}), 2).is_err());
    assert!(CommentFeeds::pin(&mut doc, &registry, &vortex, &owner(), &json!({"comment": FIRST, "pinned": true})).is_err());
    assert!(CommentFeeds::remove(&mut doc, &registry, &vortex, &owner(), &first()).is_err());
    assert_eq!(doc, before, "no change was kept behind a refusal");
    // A registered engine is known by the registry alone: its feed does not wait on the catalog.
    let edited = CommentFeeds::add(&mut doc, &registry, &llama(), &owner(), &json!({"text": "x"}), 3, &mut draws());
    assert_eq!(edited.unwrap()["known"], true);
}

#[test]
fn a_kept_comment_reads_back_as_it_was_written() {
    let mut comment = Comment::new(FIRST.into(), "alice".into(), 5, "a\nb".into(), CommentLabels::default());
    let labels = CommentLabels::default().with(&LabelsAsked::of(&json!({"machine": "sierra"})).unwrap());
    assert!(comment.edit(None, labels, 6));
    assert!(comment.pin(true));
    assert!(!comment.pin(true), "negative: a pin already there changes nothing");
    assert_eq!(Comment::read(&comment.value()).unwrap(), comment);
    assert_eq!(
        comment.value(),
        json!({"id": FIRST, "author": "alice", "createdAt": 5, "editedAt": 6, "text": "a\nb", "machine": "sierra", "pinned": true})
    );
}

#[test]
fn the_last_comment_taken_away_leaves_no_empty_section() {
    let (registry, mut doc, mut draw) = (registry(), Document::new(), draws());
    let vllm = Subject::of("engine", "vllm").unwrap();
    CommentFeeds::add(&mut doc, &registry, &llama(), &owner(), &json!({"text": "a"}), 1, &mut draw).unwrap();
    CommentFeeds::add(&mut doc, &registry, &vllm, &owner(), &json!({"text": "b"}), 1, &mut draw).unwrap();
    CommentFeeds::remove(&mut doc, &registry, &llama(), &owner(), &first()).unwrap();
    assert_eq!(
        doc["comments"],
        json!({"engine": {"vllm": [doc["comments"]["engine"]["vllm"][0].clone()]}}),
        "the emptied feed is no key"
    );
    CommentFeeds::remove(&mut doc, &registry, &vllm, &owner(), &json!({"comment": "cmt-00000002"})).unwrap();
    assert!(doc.is_empty(), "no comments leave nothing behind");
}

#[test]
fn readers_read_feeds_and_the_guard_keeps_a_viewer_from_writing() {
    assert_eq!(RouteAccess::kind("GET", "/api/comments"), Access::Session);
    assert!(RouteAccess::viewer_may("GET", "/api/comments"));
    for path in ["/api/comments/add", "/api/comments/edit", "/api/comments/remove", "/api/comments/pin"] {
        assert_eq!(RouteAccess::kind("POST", path), Access::Session);
        assert!(!RouteAccess::viewer_may("POST", path), "{path}");
        assert!(RouteAccess::role_may("admin", "POST", path), "{path}");
    }
}

/// Each id as a row of a list comes back from one tally of them all.
fn tallied(doc: &Document, ids: &[&str]) -> Vec<Value> {
    let tally = CommentFeeds::tally(doc, SubjectKind::Engine, ids);
    ids.iter()
        .map(|id| {
            let mut row = json!({"id": id});
            tally.tell(id, &mut row);
            row
        })
        .collect()
}

/// A list that draws a number of comments beside each subject (#339) reads it here, so the row's number is the reading of the feed a
/// page of comments makes: what is kept is counted, a subject nobody commented on answers nought with the key on the row, and an id that
/// is no subject's name gets no number of it.
#[test]
fn the_tally_counts_what_the_feed_lists_and_says_nought_out_loud() {
    let kept = |n: u8| json!({"id": format!("cmt-0000000{n}"), "author": "alice", "createdAt": 1, "text": "ok", "pinned": false});
    let mut doc = Document::new();
    doc.insert("comments".into(), json!({"engine": {"llama-server": [kept(1), kept(2)]}}));
    let rows = tallied(&doc, &["llama-server", "vortex"]);
    assert_eq!(rows[0]["comments"], json!(2), "the number is what the feed holds: two comments");
    assert!(rows[0].get("commentsUnreadable").is_none(), "a count that was read says nothing else: {}", rows[0]);
    assert_eq!(rows[1]["comments"], json!(0), "an engine nobody commented on answers nought, and the row carries the key");
    assert!(
        tallied(&doc, &[""]).iter().all(|row| row.get("comments").is_none()),
        "an id that is no subject's name has no feed, and no number is said of it"
    );
}

/// One subject's feed kept in a shape this version cannot read (#339): its own row loses the number — a nought there would be drawn as
/// an engine nobody commented on — and says the words the feed page refuses with; the other rows keep their counts.
#[test]
fn a_feed_the_tally_cannot_read_says_words_and_leaves_the_other_counts_alone() {
    let mut doc = Document::new();
    doc.insert(
        "comments".into(),
        json!({"engine": {"llama-server": {"note": "no list at all"},
        "vortex": [{"id": "cmt-00000001", "author": "alice", "createdAt": 1, "text": "ok", "pinned": false}]}}),
    );
    let rows = tallied(&doc, &["llama-server", "vortex"]);
    assert!(rows[0].get("comments").is_none(), "a count that was not read is not shown as nought: {}", rows[0]);
    assert!(
        rows[0]["commentsUnreadable"]
            .as_str()
            .unwrap()
            .starts_with("the comments kept on engine \"llama-server\" cannot be read: "),
        "the row says why, in the words the feed page refuses with: {}",
        rows[0]
    );
    assert_eq!(rows[1]["comments"], json!(1), "another subject's unreadable feed does not stop the list from counting");
}
