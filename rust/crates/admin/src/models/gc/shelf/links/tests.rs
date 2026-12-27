//! The links of the libraries elsewhere (#787). A build may name its model through one, and the clean-up knew the links of the models folder alone: it offered the
//! file the build reads.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use crate::app::App;
use crate::models::gc::ModelGc;
use crate::models::gc::rename::left::Left;
use crate::models::gc::tests::{put, refused, topology};
use crate::models::store_probe::{MARKER_NAME, StoreProbe};
use crate::models::stores::StoreRegistry;
use crate::tests::{HandClock, TestApp, TestFolder};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

const REAL: &str = "birch/maker/Q4/birch.gguf";
const NEAR: &str = "birch/maker/Q8/birch.gguf";
/// The same two in every place there is.
const EVERYWHERE: [(&str, &str); 6] =
    [("here", REAL), ("here", NEAR), ("lib-a", REAL), ("lib-a", NEAR), ("lib-b", REAL), ("lib-b", NEAR)];
/// Longer than a look is taken for a new one.
const LATER: u64 = 60;

/// A controller with two libraries beside its models folder.
struct Stand {
    folder: TestFolder,
    clock: Arc<HandClock>,
    app: Arc<App>,
}

impl Stand {
    const LIBRARIES: [&str; 2] = ["lib-a", "lib-b"];

    /// `files`: the place of each and its path there. `links`: the place of each, where it stands there, and its words. Nobody has looked at a library yet.
    fn new(name: &str, files: &[(&str, &str)], links: &[(&str, &str, &str)]) -> Self {
        let folder = TestFolder::new(&format!("gc-links-away-{name}"));
        let clock = HandClock::at(100_000);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let stand = Self { folder, clock, app };
        for id in Self::LIBRARIES {
            std::fs::create_dir_all(stand.root(id)).unwrap();
            stand.is_marked(id, id);
        }
        let stores = Self::LIBRARIES.map(|id| json!({"id": id, "name": id, "path": stand.root(id).to_string_lossy()}));
        stand.app.admin.saving(|doc| doc.insert("modelStores".to_string(), json!(stores)));
        for (place, rel) in files {
            stand.file(place, rel);
        }
        for (place, at, words) in links {
            stand.link(place, at, words);
        }
        stand
    }

    /// The same, looked at.
    fn looked_at(name: &str, files: &[(&str, &str)], links: &[(&str, &str, &str)]) -> Self {
        let stand = Self::new(name, files, links);
        stand.look();
        stand
    }

    fn look(&self) {
        StoreRegistry::of(&self.app).statuses(true);
    }

    fn root(&self, place: &str) -> PathBuf {
        if place == "here" { self.app.models_dir() } else { self.folder.path.join(place) }
    }

    /// The library mounted at the folder of `place` is `id`.
    fn is_marked(&self, place: &str, id: &str) {
        std::fs::write(self.root(place).join(MARKER_NAME), json!({"id": id, "name": id}).to_string()).unwrap();
    }

    fn file(&self, place: &str, rel: &str) {
        let at = self.root(place).join(rel);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, b"weights").unwrap();
    }

    /// A link by its `words`. `{here}`, `{lib-a}` and `{lib-b}` in them are the folders of the three places.
    fn link(&self, place: &str, at: &str, words: &str) {
        let places = ["here"].into_iter().chain(Self::LIBRARIES);
        let words = places
            .fold(words.to_string(), |words, place| words.replace(&format!("{{{place}}}"), &self.root(place).to_string_lossy()));
        let at = self.root(place).join(at);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(words, at).unwrap();
    }

    /// The one saved build, on a machine nobody heard of.
    fn build(&self, config: &Value) {
        topology(&self.app, &[("box", 1, config.clone())], json!({}));
    }

    /// The build that says its model so in its field.
    fn says(&self, model: &str) {
        self.build(&json!({"RUNNER": "llama-server", "MODEL_FILE": model}));
    }

    /// What of the models folder it needs, as the page is told it: no look is made for that.
    fn here(&self) -> Vec<String> {
        let list = ModelGc::of(&self.app).list_unused();
        Self::needed(&list["files"])
    }

    /// What of the library `id` it needs, by its rows.
    fn of(&self, id: &str) -> Vec<String> {
        let mut rows = StoreRegistry::of(&self.app).library_files(false, true);
        ModelGc::of(&self.app).name_libraries(&mut rows);
        let library = rows.iter().find(|library| library["id"] == id).unwrap();
        Self::needed(&library["files"])
    }

    fn needed(rows: &Value) -> Vec<String> {
        let rows = rows.as_array().unwrap().iter().filter(|row| row["referencedBy"] != json!([]));
        let mut needed: Vec<String> = rows.map(|row| row["path"].as_str().unwrap().to_string()).collect();
        needed.sort();
        needed
    }

    /// The answer to the deletion of `rel` of the models folder: how it was refused; nothing where the file went.
    fn deletion(&self, rel: &str) -> Option<u16> {
        refused(&self.app, json!([rel])).map(|(status, _)| status)
    }
}

/// A build that names its model by a link of a library reads the file it leads to: there, in another library or on this disk. However the link is made, whichever
/// library has it and wherever the build says it. Which library a machine has under which folder nobody here knows, so each place keeps its file of that path.
#[test]
fn a_file_a_build_reads_through_a_link_of_a_library_is_its() {
    for (links, said) in [
        (&[("lib-a", "pine", "birch/maker")][..], "pine/Q4/birch.gguf"),
        (&[("lib-b", "pine", "birch/maker")], "pine/Q4/birch.gguf"),
        (&[("lib-a", "pine/maker", "../birch/maker")], "pine/maker/Q4/birch.gguf"),
        (&[("lib-b", "pine", "{lib-b}/birch/maker")], "pine/Q4/birch.gguf"),
        (&[("lib-a", "elm", "pine"), ("lib-a", "pine", "birch")], "elm/maker/Q4/birch.gguf"),
        (&[("lib-a", "all", ".")], "all/birch/maker/Q4/birch.gguf"),
        // Out of the library it stands in, by either kind of words: to another one, to this disk, and from this disk to a library.
        (&[("lib-a", "pine", "../lib-b/birch/maker")], "pine/Q4/birch.gguf"),
        (&[("lib-b", "pine", "{here}/birch/maker")], "pine/Q4/birch.gguf"),
        (&[("here", "pine", "{lib-b}/birch/maker")], "pine/Q4/birch.gguf"),
        (&[("lib-a", "elm", "{lib-b}/pine"), ("lib-b", "pine", "{here}/birch")], "elm/maker/Q4/birch.gguf"),
        // By the folder another machine has the library under (#768).
        (&[("lib-a", "pine", "/mnt/nas/birch/maker")], "pine/Q4/birch.gguf"),
    ] {
        let stand = Stand::looked_at("read-through", &EVERYWHERE, links);
        for config in [
            json!({"RUNNER": "llama-server", "MODEL_FILE": said}),
            json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--model /mnt/models/{said} --top-k 40")}),
            json!({"RUNNER": "llama-server", "MMPROJ_FILE": format!("~/models/{said}")}),
        ] {
            stand.build(&config);
            assert_eq!(
                (stand.here(), stand.of("lib-a"), stand.of("lib-b")),
                (vec![REAL.into()], vec![REAL.into()], vec![REAL.into()]),
                "{links:?}, {config}"
            );
            assert_eq!(stand.deletion(REAL), Some(409), "{links:?}, {config}");
        }
        assert_eq!(stand.deletion(NEAR), None, "negative: the file beside it goes, {links:?}");
        assert!(stand.root("here").join(REAL).exists() && !stand.root("here").join(NEAR).exists());
    }
}

/// A link to one file, and one to a model that is a folder.
#[test]
fn a_link_of_a_library_may_lead_to_one_file_or_to_a_model_s_folder() {
    let folder = "hazel/maker/default";
    let files = ["config.json", "model.safetensors"].map(|file| format!("{folder}/{file}"));
    let files: Vec<(&str, &str)> = files.iter().map(|rel| ("lib-b", rel.as_str())).chain(EVERYWHERE).collect();
    let links = [("lib-b", "pine/one.gguf", "../birch/maker/Q4/birch.gguf"), ("lib-b", "elm", folder)];
    let stand = Stand::looked_at("one-file", &files, &links);
    stand.says("pine/one.gguf");
    assert_eq!((stand.here(), stand.of("lib-a")), (vec![REAL.into()], vec![REAL.into()]));
    assert_eq!(stand.of("lib-b"), [REAL, "pine/one.gguf"], "the link is a row of its library, and goes with the build too");
    stand.build(&json!({"RUNNER": "vllm", "MODEL_FILE": "elm"}));
    assert_eq!((stand.of("lib-b"), stand.here()), (vec![folder.to_string()], Vec::new()));
}

/// Two libraries may have a link at one path, and each leads to its own file; or one of them has a folder there. A build that says the path may read any.
#[test]
fn a_path_two_libraries_have_leads_to_what_each_of_them_has_there() {
    let (oak, own) = ("oak/maker/Q4/birch.gguf", "pine/Q4/birch.gguf");
    let files = [("lib-a", REAL), ("lib-b", oak), ("here", REAL), ("here", oak), ("here", NEAR)];
    let links = [("lib-a", "pine", "birch/maker"), ("lib-b", "pine", "oak/maker")];
    let stand = Stand::looked_at("one-path", &files, &links);
    stand.says(own);
    assert_eq!((stand.of("lib-a"), stand.of("lib-b")), (vec![REAL.into()], vec![oak.into()]));
    assert_eq!(stand.here(), [REAL, oak], "neither of them is the first one alone");
    let stand = Stand::looked_at("one-path-own", &[&files[..], &[("lib-a", own)]].concat(), &links[1..]);
    stand.says(own);
    assert_eq!((stand.of("lib-a"), stand.of("lib-b")), (vec![own.into()], vec![oak.into()]), "a folder of its own there");
    assert_eq!(stand.here(), [oak]);
}

/// Nobody has looked at the libraries since the caravan began, or since the link was made. The list of the page waits for no look; a deletion makes one before it asks
/// who needs the file.
#[test]
fn a_deletion_looks_at_the_libraries_before_it_asks_who_needs_the_file() {
    let stand = Stand::new("unseen", &EVERYWHERE, &[("lib-b", "pine", "birch/maker")]);
    stand.says("pine/Q4/birch.gguf");
    assert_eq!(stand.here(), Vec::<String>::new(), "no look has told of the link");
    assert_eq!(stand.deletion(REAL), Some(409));
    assert_eq!(stand.here(), [REAL], "that look told of it");
    stand.link("lib-a", "elm", "birch/maker");
    stand.says("elm/Q4/birch.gguf");
    stand.clock.pass(LATER);
    assert_eq!(stand.here(), Vec::<String>::new(), "a link made since the last look");
    assert_eq!(stand.deletion(REAL), Some(409));
    assert_eq!(stand.here(), [REAL]);
    std::fs::remove_file(stand.root("lib-a").join("elm")).unwrap();
    stand.clock.pass(LATER);
    assert_eq!(stand.deletion(REAL), None, "negative: the link is gone, and the file is nobody's");
    assert!(!stand.root("here").join(REAL).exists());
}

/// A library that does not answer here is read by the machines all the while. Its links are those of the look before, until a look tells others. So it is where
/// another library is mounted in its place. Nobody waits for it again before a deletion.
#[test]
fn the_links_of_a_library_that_does_not_answer_are_kept() {
    let stand = Stand::looked_at("silent", &EVERYWHERE, &[("lib-b", "pine", "birch/maker")]);
    stand.says("pine/Q4/birch.gguf");
    let says = stand.root("lib-b").join(StoreProbe::SAYS);
    for silent in [
        json!({"ok": false, "timeout": true, "error": "no answer in 8 s"}),
        json!({"ok": true, "exists": false}),
        json!({"ok": true, "exists": true, "marker": null}),
        json!({"ok": true, "exists": true, "marker": {"id": "lib-other", "name": "Other"}}),
    ] {
        std::fs::write(&says, silent.to_string()).unwrap();
        stand.look();
        stand.look();
        assert_eq!((stand.here(), stand.deletion(REAL)), (vec![REAL.to_string()], Some(409)), "{silent}");
    }
    std::fs::remove_file(&says).unwrap();
    std::fs::remove_file(stand.root("lib-b").join("pine")).unwrap();
    stand.clock.pass(LATER);
    assert_eq!(stand.deletion(REAL), Some(409), "a deletion does not wait for one that was silent at the last look");
    stand.look();
    assert_eq!((stand.here(), stand.deletion(REAL)), (Vec::new(), None), "negative: it answers, and has no such link");
}

/// A library that is no longer in the list, or is said to lie elsewhere, has no links here: the look at its folder told of another place.
#[test]
fn a_library_taken_off_the_list_has_no_links() {
    let stand = Stand::looked_at("off-the-list", &EVERYWHERE, &[("lib-b", "pine", "birch/maker")]);
    stand.says("pine/Q4/birch.gguf");
    assert_eq!(stand.here(), [REAL]);
    let list = stand.app.admin.read(|doc| doc["modelStores"].clone());
    let mut moved = list.clone();
    moved[1]["path"] = json!(stand.root("lib-c").to_string_lossy());
    for others in [json!([list[0]]), moved, json!([])] {
        stand.app.admin.saving(|doc| doc.insert("modelStores".to_string(), others.clone()));
        assert_eq!(stand.here(), Vec::<String>::new(), "{others}");
    }
    stand.app.admin.saving(|doc| doc.insert("modelStores".to_string(), list));
    assert_eq!(stand.here(), [REAL], "negative: the same list again");
}

/// A link that leads out of all the places, or nowhere, or round to itself, says nothing of any file; nor does one in a hidden folder, which no look goes into.
#[test]
fn a_link_of_a_library_says_nothing_of_a_file_it_does_not_lead_to() {
    let links = [
        ("lib-a", "out", "/home/user/other"),
        ("lib-a", "dead", "nothing/here"),
        ("lib-a", "ring", "ring"),
        ("lib-b", "gnir", "{lib-a}/away"),
        ("lib-a", "away", "{lib-b}/gnir"),
        ("lib-a", ".bin/pine", "../birch/maker"),
    ];
    let stand = Stand::looked_at("nowhere", &EVERYWHERE, &links);
    for (_, at, _) in links {
        stand.says(&format!("{at}/Q4/birch.gguf"));
        assert_eq!((stand.here(), stand.of("lib-a"), stand.of("lib-b")), (Vec::new(), Vec::new(), Vec::new()), "{at}");
    }
    stand.says(REAL);
    assert_eq!(stand.here(), [REAL], "negative: the file by its own path");
}

/// Another file of this disk may lie at the path of a library's link. It is not lost with the file the link leads to there: here nothing leads from the one to the
/// other. A deletion of both forgot the second with the first, and then the last file of its name went from under a build that names it by a copy.
#[test]
fn a_file_at_the_path_of_a_library_s_link_does_not_go_with_the_one_it_leads_to() {
    let own = "pine/Q4/birch.gguf";
    let stand =
        Stand::looked_at("own-file", &[("here", REAL), ("here", own), ("lib-a", REAL)], &[("lib-a", "pine", "birch/maker")]);
    let mut shelf = ModelGc::of(&stand.app).shelf();
    assert_eq!(shelf.named("birch.gguf"), [REAL, own]);
    shelf.forget(REAL);
    assert_eq!(shelf.named("birch.gguf"), [own]);
    stand.build(&json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--draft /home/user/birch.gguf"}));
    let said = ModelGc::of(&stand.app).delete(&json!({"files": [REAL, own], "withCells": []})).unwrap();
    assert_eq!((&said["deleted"], &said["kept"][0]["path"]), (&json!([REAL]), &json!(own)), "{said}");
    assert!(stand.root("here").join(own).exists());
}

/// The rows of a library name a link to a file as a file. It is no second one of its name (#768): beside it the name of a copy did not tell the file itself.
#[test]
fn a_link_of_a_library_is_no_second_file_of_its_name() {
    let only = "birch/maker/Q4/only.gguf";
    let links = [("lib-a", "pine/only.gguf", "../birch/maker/Q4/only.gguf")];
    let stand = Stand::looked_at("second-name", &[("lib-a", only), ("lib-b", REAL)], &links);
    stand.build(&json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--draft /home/user/only.gguf"}));
    assert!(stand.of("lib-a").contains(&only.to_string()), "{:?}", stand.of("lib-a"));
    stand.file("lib-b", "oak/maker/Q4/only.gguf");
    stand.look();
    assert_eq!((stand.of("lib-a"), stand.of("lib-b")), (Vec::new(), Vec::new()), "negative: two files of the name");
}

/// A rename leaves the words of a link as they are (#768). On this disk it tears a link of a library that leads here, and none that leads from one place of its
/// library to another. A rename in a library tears that one.
#[test]
fn a_rename_tears_the_links_of_the_libraries_that_lead_there() {
    let links = [("lib-a", "pine", "birch/maker"), ("lib-b", "elm", "{here}/birch/maker")];
    let stand = Stand::looked_at("rename", &EVERYWHERE, &links);
    let to = "birch/maker/Q5/birch.gguf";
    let left = |kind: &str| {
        let left = ModelGc::of_store(&stand.app, kind).left_behind(REAL, to, &[]);
        left.map(|left| (left.why, left.cells.join(" ")))
    };
    let torn = Some((Left::ByLink, "box:c1".to_string()));
    stand.says("pine/Q4/birch.gguf");
    assert_eq!((left("local"), left("library")), (None, torn.clone()), "a link inside its library");
    stand.says("elm/Q4/birch.gguf");
    assert_eq!(left("local"), torn, "a link that leads to this disk");
    stand.says("elm/Q8/birch.gguf");
    assert_eq!((left("local"), left("library")), (None, None), "negative: the file beside it");
}

/// The models folder is walked anew at each question, and the links of the libraries are not looked for: none of their folders is touched, whatever lies there.
#[test]
fn the_list_touches_no_library() {
    let stand = Stand::looked_at("untouched", &EVERYWHERE, &[("lib-b", "pine", "birch/maker")]);
    stand.says("pine/Q4/birch.gguf");
    for id in Stand::LIBRARIES {
        std::fs::remove_dir_all(stand.root(id)).unwrap();
    }
    assert_eq!(stand.here(), [REAL], "what the last look told, and no more");
    put(&stand.app, "pine/Q4/birch.gguf", b"weights");
    assert_eq!(stand.here(), [REAL, "pine/Q4/birch.gguf"], "with a file of this disk at the same path");
}
