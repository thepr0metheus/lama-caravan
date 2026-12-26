//! What the controller says of a machine's copy (issue #763). The one thing here that can cost the owner a model is a word that lets the last copy of it
//! go: every doubt below is a case of its own, and each has the same copy beside it, asked with the doubt gone.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::super::checkpoints::tests::{Answer, asked, asked_with, put};
use super::super::gc::tests::spellings;
use super::super::store_probe::{MARKER_NAME, StoreProbe};
use super::*;
use crate::tests::{HandClock, TestApp, TestFolder, basalt_pack};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};
use wire::{Headers, Percent};

/// A model nobody has but the machine that asks.
const LOST: &str = "Lost/maker/Q4/lost-Q4.gguf";
const HELD: &str = "Held/maker/Q4/held-Q4.gguf";
const BYTES: usize = 2048;

/// A controller with a model in its models folder, which its one assembly reads, and another in a library, an hour after both were written.
struct Shelves {
    folder: TestFolder,
    clock: Arc<HandClock>,
    app: Arc<App>,
    library: PathBuf,
}

impl Shelves {
    fn new(name: &str) -> Self {
        Self::after(name, 3600)
    }

    /// The same, so many seconds after both were written.
    fn after(name: &str, seconds: u64) -> Self {
        let folder = TestFolder::new(&format!("unpaired-{name}"));
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
        let clock = HandClock::at(now + seconds);
        let app = TestApp::with_clock(&folder.path, &[], clock.clone());
        let library = folder.path.join("library");
        put_whole(&app.models_dir(), HELD);
        put_whole(&library, "Other/maker/Q8/other-Q8.gguf");
        let shelves = Self { folder, clock, app, library };
        shelves.marked("lib-a");
        shelves.app.admin.saving(|doc| {
            let row = json!({"id": "lib-a", "name": "NAS", "path": shelves.library.to_string_lossy()});
            doc.insert("modelStores".to_string(), json!([row]));
        });
        shelves.nobody_reads_another();
        shelves
    }

    /// Its one assembly reads the model of the models folder.
    fn nobody_reads_another(&self) {
        self.assemblies(&[("c22000", json!({"RUNNER": "llama", "MODEL_FILE": HELD}))]);
    }

    /// The controller started again, its settings file as it is now.
    fn started_again(&mut self) {
        self.app = TestApp::with_clock(&self.folder.path, &[], self.clock.clone());
    }

    fn marked(&self, id: &str) {
        std::fs::write(self.library.join(MARKER_NAME), json!({"id": id, "name": "NAS"}).to_string()).unwrap();
    }

    /// The saved assemblies, each by its config.
    fn assemblies(&self, configs: &[(&str, Value)]) {
        let slots: serde_json::Map<String, Value> = configs
            .iter()
            .map(|(id, config)| ((*id).to_string(), json!({"id": id, "hostId": "box", "config": config})))
            .collect();
        self.app.admin.saving(|doc| {
            doc.insert("topology".to_string(), json!({"serverSlots": slots, "hosts": {}}));
        });
    }

    /// A machine asks of its copy of `rel`, of so many bytes.
    fn asks(&self, rel: &str, bytes: usize) -> Answer {
        let mut fields = Headers::new();
        fields.push("Range", "bytes=0-0");
        asked_with(&self.app, &format!("?path={}&copyBytes={bytes}", Percent::encode_path(rel)), fields)
    }

    /// The word for a copy no library gives: that of the body, with who it stays for.
    fn word(&self, rel: &str) -> (String, Value) {
        let answer = self.asks(rel, BYTES);
        assert_eq!(answer.status, 404, "{rel}: {}", answer.head);
        let body: Value = serde_json::from_slice(&answer.body).unwrap();
        assert_eq!(body["ok"], json!(false));
        (body["unpaired"].as_str().unwrap().to_string(), body["neededBy"].clone())
    }

    /// The word for a copy whose name a library has a file of.
    fn beside(&self, rel: &str) -> Option<String> {
        self.says(rel, BYTES, "X-Caravan-Unpaired")
    }

    /// What the head of the answer says by `field` of a copy of so many bytes, of a file a library has.
    fn says(&self, rel: &str, bytes: usize, field: &str) -> Option<String> {
        let answer = self.asks(rel, bytes);
        assert_eq!(answer.status, 206, "{rel}: {}", answer.head);
        said_by(&answer, field)
    }

    /// Whether the controller says that the library's file lies there for good, though it has no header to prove itself whole by.
    fn is_settled(&self, rel: &str) -> bool {
        self.asks(rel, BYTES).head.lines().any(|line| line.starts_with("X-Caravan-Settled: "))
    }

    /// The file `rel` of the models folder was written so many seconds ago.
    fn written_ago(&self, rel: &str, seconds: u64) {
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs_f64(self.app.now()) - Duration::from_secs(seconds);
        std::fs::File::options().write(true).open(self.app.models_dir().join(rel)).unwrap().set_modified(at).unwrap();
    }

    fn is_free(&self, rel: &str, why: &str) {
        assert_eq!(self.word(rel), (Unpaired::GoesFirst.word().to_string(), json!([])), "{why}");
    }

    fn stays(&self, word: Unpaired, rel: &str, why: &str) {
        assert_eq!(self.word(rel).0, word.word(), "{why}");
    }
}

/// What the head of an answer says by `field`.
fn said_by(answer: &Answer, field: &str) -> Option<String> {
    answer.head.lines().find_map(|line| line.strip_prefix(field)?.strip_prefix(": ")).map(str::to_string)
}

/// A model file that is all there, of `BYTES`.
fn put_whole(root: &Path, rel: &str) -> PathBuf {
    let (at, whole) = (root.join(rel), gguf(&[(496, 0)], 1984));
    assert_eq!(whole.len(), BYTES);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, whole).unwrap();
    at
}

/// A GGUF of tensors of 32-bit numbers — how many, and where they begin among the data — and so many bytes of data.
fn gguf(tensors: &[(u64, u64)], data: usize) -> Vec<u8> {
    let mut out = [&b"GGUF"[..], &3_u32.to_le_bytes(), &(tensors.len() as u64).to_le_bytes(), &0_u64.to_le_bytes()].concat();
    for (numbers, offset) in tensors {
        let named = [&1_u64.to_le_bytes()[..], b"w"].concat();
        let shape = [&1_u32.to_le_bytes()[..], &numbers.to_le_bytes(), &0_u32.to_le_bytes()].concat();
        out.extend([named, shape, offset.to_le_bytes().to_vec()].concat());
    }
    out.resize(out.len().next_multiple_of(32) + data, 7);
    out
}

#[test]
fn whoever_asks_for_a_file_alone_is_answered_as_before() {
    let shelves = Shelves::new("as-before");
    let gone = asked(&shelves.app, &format!("?path={LOST}"));
    assert_eq!((gone.status, gone.body.len()), (404, 0), "a scout of before reads an empty answer");
    let there = asked(&shelves.app, &format!("?path={HELD}"));
    assert_eq!((there.status, there.body.len()), (200, BYTES));
    assert!(!there.head.contains("X-Caravan-Unpaired"), "{}", there.head);
}

/// The rule itself (issue #763): a copy goes first when no library has its file and no assembly names it. The word is the one a machine deletes by, so
/// it is written out here.
#[test]
fn a_copy_of_a_file_no_library_has_and_nobody_reads_goes_first() {
    let shelves = Shelves::new("free");
    assert_eq!(shelves.word(LOST), ("goes-first".to_string(), json!([])), "every library was read, and none has it");
    assert_eq!(shelves.beside(HELD).as_deref(), Some("goes-first"), "nor is it kept beside another whole file of its name");
    for unread in ["many", "-1", "1.5"] {
        let parsed = Parsed::of(&format!("/api/models/download?path={LOST}&copyBytes={unread}"));
        let refused = MachineCopy::asked(&shelves.app, &parsed, LOST).err().map(|error| error.status);
        assert_eq!(refused, Some(400), "a copy of no known size is no question: {unread:?}");
    }
}

/// A controller just started has not looked at its libraries yet, and a machine asks right then: its look for room goes on over a restart.
#[test]
fn a_controller_just_started_looks_at_its_libraries_before_it_speaks_of_a_copy() {
    let there = "Other/maker/Q8/other-Q8.gguf";
    assert_eq!(Shelves::new("just-started").beside(there), Some(Unpaired::GoesFirst.word().to_string()));
}

#[test]
fn a_library_that_cannot_be_read_to_its_end_says_of_no_copy_that_it_is_lost() {
    type Doubt<'a> = (&'a str, &'a dyn Fn(&Shelves));
    let doubts: [Doubt<'_>; 8] = [
        ("the library does not answer", &|shelves| {
            let hangs = json!({"ok": false, "timeout": true, "error": "no answer in 8 s"});
            std::fs::write(shelves.library.join(StoreProbe::SAYS), hangs.to_string()).unwrap();
        }),
        ("the library is not mounted", &|shelves| std::fs::remove_file(shelves.library.join(MARKER_NAME)).unwrap()),
        ("another library is mounted in its place", &|shelves| shelves.marked("lib-b")),
        ("the library's folder is gone", &|shelves| std::fs::remove_dir_all(&shelves.library).unwrap()),
        ("the library is empty", &|shelves| std::fs::remove_dir_all(shelves.library.join("Other")).unwrap()),
        ("the models folder is empty", &|shelves| std::fs::remove_dir_all(shelves.app.models_dir().join("Held")).unwrap()),
        ("the models folder is gone", &|shelves| std::fs::remove_dir_all(shelves.app.models_dir()).unwrap()),
        ("the file is on its way there", &|shelves| {
            put(&shelves.library, &format!("{LOST}.part"), 7, b'l');
        }),
    ];
    for (at, (why, doubt)) in doubts.iter().enumerate() {
        let shelves = Shelves::new(&format!("doubt-{at}"));
        shelves.is_free(LOST, "the same copy a moment before");
        doubt(&shelves);
        shelves.stays(Unpaired::Unknown, LOST, why);
    }
}

/// A controller whose settings file does not read starts with none (`Store::unread`): no assembly, and no library but the models folder. It cannot say
/// that nobody needs a copy, nor that one may go first, whatever is in its memory by then. Its settings come back out of a backup, and a copy that went does not.
#[test]
fn a_controller_that_did_not_read_its_settings_says_of_no_copy_that_it_may_go() {
    let mut shelves = Shelves::new("no-assembly");
    shelves.app.admin.save().unwrap();
    let settings = shelves.app.admin.store().path().to_path_buf();
    let whole = std::fs::read(&settings).unwrap();
    for left in [&whole[..whole.len() / 2], b"", b"[]"] {
        std::fs::write(&settings, left).unwrap();
        shelves.started_again();
        shelves.stays(Unpaired::Unknown, LOST, &format!("{} bytes are left of the settings", left.len()));
        assert_eq!(shelves.beside(HELD).as_deref(), Some(Unpaired::Unknown.word()), "nor of one beside another file of its name");
        shelves.nobody_reads_another();
        shelves.stays(Unpaired::Unknown, LOST, "one assembly in memory is not all there are");
    }
    std::fs::write(&settings, &whole).unwrap();
    shelves.started_again();
    shelves.is_free(LOST, "negative: the same settings, whole");
    assert_eq!(shelves.beside(HELD).as_deref(), Some(Unpaired::GoesFirst.word()));
}

/// Nor does it say how the file of a library lies, or that no library has one: the library a copy came from may be one it does not know of now. Whoever clears a place keeps every copy then.
#[test]
fn a_controller_that_did_not_read_its_settings_lets_no_copy_go_by_its_pair() {
    let mut shelves = Shelves::new("unread-pair");
    let table = "Held/maker/Q4/table.txt";
    std::fs::write(shelves.app.models_dir().join(table), b"words").unwrap();
    let says = |shelves: &Shelves| {
        let of_files = [HELD, table].map(|rel| {
            let answer = shelves.asks(rel, BYTES);
            // Its mark is said to whoever asks for the file, of a copy or not.
            let said = answer.head.lines().filter_map(|line| line.strip_prefix("X-Caravan-"));
            said.filter(|said| !said.starts_with("Source: ")).map(str::to_string).collect::<Vec<_>>()
        });
        let probe = CopiesProbe::named("0f3a");
        let of_none = [format!("{LOST}&copyBytes={BYTES}&pairOnly=1"), format!("{probe}&copyBytes=0")].map(|copy| {
            let answer = asked(&shelves.app, &format!("?path={copy}"));
            serde_json::from_slice::<Value>(&answer.body).unwrap()["unpaired"].clone()
        });
        (of_files, of_none)
    };
    shelves.app.admin.save().unwrap();
    let settings = shelves.app.admin.store().path().to_path_buf();
    let whole = std::fs::read(&settings).unwrap();
    std::fs::write(&settings, b"").unwrap();
    shelves.started_again();
    let nothing = vec!["Unpaired: unknown".to_string()];
    assert_eq!(says(&shelves), ([nothing.clone(), nothing], [json!("unknown"), json!("unknown")]));

    std::fs::write(&settings, whole).unwrap();
    shelves.started_again();
    let ([held, small], of_none) = says(&shelves);
    assert!(held.iter().any(|said| said.starts_with("Pieces: ")), "negative: the same settings, whole: {held:?}");
    assert!(small.contains(&"Settled: yes".to_string()), "negative: {small:?}");
    assert_eq!(
        of_none,
        [Value::Null, json!("goes-first")],
        "negative: no library has the one, and the other lies on that machine alone"
    );
}

/// A caravan of no assembly, its settings read or none kept yet, does not know who needs a copy either: the question is asked by a machine that runs
/// assemblies, and it was paired with a caravan that had them.
#[test]
fn a_controller_of_no_assembly_says_of_no_copy_that_nobody_needs_it() {
    let shelves = Shelves::new("none-saved");
    shelves.assemblies(&[]);
    shelves.stays(Unpaired::Unknown, LOST, "no assembly is saved");
    shelves.nobody_reads_another();
    shelves.is_free(LOST, "negative: one is, and it reads another model");
}

#[test]
fn a_folder_of_the_library_nobody_may_read_leaves_the_question_open() {
    use std::os::unix::fs::PermissionsExt;
    let shelves = Shelves::new("closed");
    let closed = shelves.library.join("Closed");
    std::fs::create_dir_all(&closed).unwrap();
    let may = |mode: u32| std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
    may(0o000);
    let word = shelves.word(LOST).0;
    may(0o755);
    if std::fs::read_dir("/var/root").is_err() && std::fs::read_dir("/root").is_err() {
        assert_eq!(word, Unpaired::Unknown.word(), "the file may lie in there");
    }
    shelves.is_free(LOST, "negative: the same folder open");
}

#[test]
fn a_file_moved_to_another_folder_is_no_lost_file() {
    for (at, in_library) in [true, false].into_iter().enumerate() {
        let shelves = Shelves::new(&format!("moved-{at}"));
        let root = if in_library { shelves.library.clone() } else { shelves.app.models_dir() };
        put(&root, "Renamed/maker/Q4/lost-Q4.gguf", BYTES + 1, b'l');
        shelves.is_free(LOST, "a file of that name and of other bytes is another file");
        let moved = put(&root, "Moved/maker/Q4/lost-Q4.gguf", BYTES, b'l');
        shelves.stays(Unpaired::Moved, LOST, "the same name and size in another folder");
        shelves.assemblies(&[("c22001", json!({"RUNNER": "llama", "MODEL_FILE": LOST}))]);
        let needed = (Unpaired::Needed.word().to_string(), json!(["box:c22001"]));
        assert_eq!(shelves.word(LOST), needed, "an assembly starts by the old path, and only the copy lies there");
        shelves.nobody_reads_another();
        std::fs::create_dir_all(root.join("#recycle")).unwrap();
        std::fs::rename(moved, root.join("#recycle/lost-Q4.gguf")).unwrap();
        shelves.is_free(LOST, "what was deleted into the bin is deleted");
    }
}

/// A folder of a library may be a link to a folder of another disk. The look went past it: a file moved in there was said to be in no library, and
/// the machine's copy went as the last one of a model nobody has (issue #772).
#[test]
fn a_file_moved_behind_a_link_to_a_folder_is_no_lost_file() {
    use std::os::unix::fs::symlink;
    let shelves = Shelves::new("moved-behind");
    let far = shelves.folder.path.join("another disk");
    let there = put(&far, "maker/Q4/lost-Q4.gguf", BYTES, b'l');
    shelves.is_free(LOST, "negative: the folder is no part of the library");
    symlink(&far, shelves.library.join("Linked")).unwrap();
    shelves.stays(Unpaired::Moved, LOST, "the library gives it as Linked/maker/Q4/lost-Q4.gguf");
    // A folder may be reached by two links, and by one that leads back to a folder it lies in.
    symlink(&shelves.library, far.join("back")).unwrap();
    symlink(&far, shelves.library.join("Again")).unwrap();
    shelves.stays(Unpaired::Moved, LOST, "each folder is read once");
    std::fs::remove_file(there).unwrap();
    shelves.is_free(LOST, "negative: read to the end, and it is not there");
    std::fs::rename(&far, shelves.folder.path.join("unmounted")).unwrap();
    shelves.stays(Unpaired::Unknown, LOST, "the disk behind the links is away, and the file may lie there");
}

#[test]
fn a_copy_an_assembly_reads_stays_and_the_assembly_is_named() {
    let shelves = Shelves::new("needed");
    let named = |config: Value, rel: &str| {
        shelves.assemblies(&[("c22001", config), ("c22002", json!({"RUNNER": "llama", "MODEL_FILE": HELD}))]);
        shelves.word(rel)
    };
    let stays = (Unpaired::Needed.word().to_string(), json!(["box:c22001"]));
    assert_eq!(named(json!({"RUNNER": "llama", "MODEL_FILE": LOST}), LOST), stays, "its model");
    assert_eq!(
        named(json!({"RUNNER": "llama", "MODEL_FILE": HELD, "MMPROJ_FILE": LOST}), LOST),
        stays,
        "a companion of its model"
    );
    let words = json!({"RUNNER": "llama", "MODEL_FILE": HELD, "EXTRA_ARGS": format!("--lora {LOST}")});
    assert_eq!(named(words, LOST), stays, "a word of its command");
    let split = json!({"RUNNER": "llama", "MODEL_FILE": "Lost/maker/Q4/big-00001-of-00002.gguf"});
    assert_eq!(named(split, "Lost/maker/Q4/big-00002-of-00002.gguf"), stays, "a part of a model named by its first");
}

/// Issue #763: an assembly that writes the path another way starts by it, and the machine keeps the copy under the plain one. That copy was
/// nobody's: it would have gone from under its assembly, and no library had the file.
#[test]
fn a_copy_stays_whichever_way_the_assembly_writes_its_path() {
    let shelves = Shelves::new("spelled");
    let stays = (Unpaired::Needed.word().to_string(), json!(["box:c22001"]));
    for path in spellings(LOST) {
        for config in [
            json!({"RUNNER": "llama", "MODEL_FILE": path}),
            json!({"RUNNER": "llama", "MODEL_FILE": HELD, "MMPROJ_FILE": path}),
            json!({"RUNNER": "llama", "MODEL_FILE": HELD, "EXTRA_ARGS": format!("--lora {path}")}),
            json!({"RUNNER": "llama", "MODEL_FILE": HELD, "EXTRA_ARGS": format!("--lora=/mnt/models/{path}")}),
        ] {
            shelves.assemblies(&[("c22001", config.clone())]);
            assert_eq!(shelves.word(LOST), stays, "{config}");
        }
        shelves.assemblies(&[("c22001", json!({"RUNNER": "llama", "MODEL_FILE": LOST}))]);
        assert_eq!(shelves.word(&path), stays, "asked by another spelling: {path}");
    }
    for beside in [format!("../{LOST}"), LOST.replace("maker", "maker..x")] {
        shelves.assemblies(&[("c22001", json!({"RUNNER": "llama", "MODEL_FILE": beside}))]);
        shelves.is_free(LOST, &format!("negative: {beside} is another file"));
    }
}

/// Issue #763: a file of the library may be a link to one that lies elsewhere. While the link leads to a file, that file is compared. A link that
/// leads nowhere just now, or out of the models folder, hides a file that may still be there: the copy may be the last one its assembly starts
/// by, and stays. So it is where the link is a folder on the way to the file.
#[test]
fn a_copy_whose_file_is_a_link_goes_only_by_the_file_the_link_leads_to() {
    let link = |to: &Path, at: PathBuf| {
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(to, at).unwrap();
    };
    let shelves = Shelves::new("links");
    let far = shelves.library.parent().unwrap().join("another disk");
    let (there, empty) = (put_whole(&far, "x.gguf"), far.join("nothing mounted"));
    std::fs::create_dir(&empty).unwrap();
    let models = shelves.app.models_dir();
    let named = |rel: &str| shelves.assemblies(&[("c22001", json!({"RUNNER": "llama", "MODEL_FILE": rel}))]);

    link(&shelves.app.models_dir().join(HELD), models.join("Linked/inside.gguf"));
    assert_eq!(shelves.beside("Linked/inside.gguf"), Some(Unpaired::GoesFirst.word().to_string()), "a whole file, at rest");
    link(&there, models.join("Linked/outside.gguf"));
    let refused = shelves.asks("Linked/outside.gguf", BYTES);
    assert_eq!(
        (refused.status, refused.body.len()),
        (403, 0),
        "no word at all, and the machine leaves the copy: {}",
        refused.head
    );
    link(&empty, shelves.library.join("Linked/mount"));
    for (root, more) in [(&models, None), (&shelves.library, Some("Linked/mount/x.gguf"))] {
        link(&far.join("gone.gguf"), root.join("Linked/dead.gguf"));
        link(&far.join("unmounted"), root.join("Linked/folder"));
        for rel in ["Linked/dead.gguf", "Linked/folder/x.gguf", "Linked/folder/deep/x.gguf"].into_iter().chain(more) {
            for who in ["", rel] {
                named(who);
                shelves.stays(Unpaired::Unknown, rel, &format!("{rel}, named: {who:?}"));
            }
        }
        std::fs::remove_dir_all(root.join("Linked")).unwrap();
    }
    named("");
    shelves.is_free(LOST, "negative: no link on its way");
    link(&far, shelves.library.join("Linked"));
    shelves.is_free("Linked/gone.gguf", "negative: the folder behind the link reads, and has no such file");
}

/// What a start reads without the build naming it (#762). GR00T's backbone: a build may leave its field empty, and the line of the engine says the
/// folder. MiniCPM-o: a build picks one file of ten, and its start takes their folder. And a build that names a folder reads every file in it. Such
/// a copy may be the only one of its model.
#[test]
fn a_copy_a_start_reads_stays_whether_or_not_its_build_names_it() {
    const BACKBONE: &str = "Cosmos-Reason2-2B/nvidia/BF16/model-00001-of-00002.safetensors";
    let shelves = Shelves::new("read-at-start");
    let reads = |config: Value| shelves.assemblies(&[("c22001", config)]);
    let stays = (Unpaired::Needed.word().to_string(), json!(["box:c22001"]));
    for config in [
        json!({"RUNNER": "gr00t", "MODEL_FILE": "Policy/author/BF16", "GR00T_BACKBONE": ""}),
        json!({"RUNNER": "gr00t", "MODEL_FILE": "Policy/author/BF16"}),
    ] {
        reads(config.clone());
        assert_eq!(shelves.word(BACKBONE), stays, "a file in the folder: {config}");
        assert_eq!(
            shelves.word("Cosmos-Reason2-2B/nvidia/BF16"),
            stays,
            "the folder itself, one copy of the machine's: {config}"
        );
        shelves.is_free(LOST, "negative: a copy nobody reads, beside it");
    }
    reads(json!({"RUNNER": "minicpm-omni", "MODEL_FILE": "Omni/maker/Q4/omni.gguf"}));
    for beside in ["Omni/maker/default/token2wav.gguf", "Omni/maker/Q4/audio.gguf"] {
        assert_eq!(shelves.word(beside), stays, "{beside}: its start reads the folder of the file the build names");
    }
    shelves.is_free("Omni/other/default/token2wav.gguf", "negative: a folder beside it");
    reads(json!({"RUNNER": "vllm", "MODEL_FILE": "Folder/maker/BF16"}));
    for inside in ["Folder/maker/BF16", "Folder/maker/BF16/model-00002-of-00003.safetensors", "Folder/maker/BF16/config.json"] {
        assert_eq!(shelves.word(inside), stays, "{inside}: the build names the folder, and no library has it any more");
    }
    shelves.is_free("Folder/maker/BF16-new/config.json", "negative: a folder whose name only begins so");
    let table = "Qwen4-35B-A3B-Strata/strata-engine/compact";
    for config in [
        json!({"RUNNER": "strata", "MODEL_FILE": format!("{table}/Qwen4-35B-A3B-Compact.strata")}),
        json!({"RUNNER": "llama", "MODEL_FILE": HELD, "EXTRA_ARGS": format!("--lora {table}/Qwen4-35B-A3B-PLE-Q4.gguf")}),
    ] {
        reads(config.clone());
        assert_eq!(shelves.word(&format!("{table}/notes.bin")), stays, "a folder of an engine's table is one model: {config}");
    }
}

/// What a program of the operator's takes beside the model nobody here knows (#768): the machine's copy of a file that lay there may be the last one,
/// and it stays for the build, as the file itself does in the library.
#[test]
fn a_copy_of_what_lay_beside_the_model_of_an_own_line_stays() {
    let shelves = Shelves::new("own-line");
    let line = json!({"command": "serve --model {model} --port {port}"});
    let row = json!({"number": "E1", "name": null, "engine": "seer", "version": {"kind": "none"}, "place": 1, "launch": line});
    shelves.app.admin.saving(|doc| doc.insert("engineIds".to_string(), json!({"next": 2, "ids": [row]})));
    let beside = ["Lost/maker/Q4/voice.gguf", "Lost/maker/Q4/parts/words.json", "Lost/maker/Q4/parts"];
    shelves.assemblies(&[("c22001", json!({"RUNNER": "seer", "MODEL_FILE": LOST}))]);
    for rel in beside.into_iter().chain([LOST]) {
        assert_eq!(shelves.word(rel), (Unpaired::Needed.word().to_string(), json!(["box:c22001"])), "{rel}");
    }
    for rel in ["Lost/maker/Q8/lost-Q8.gguf", "Lost/maker/Q4-old/voice.gguf", "Lost/maker/words.json"] {
        shelves.is_free(rel, "negative: it lay in no folder of the model's file");
    }
    shelves.assemblies(&[("c22001", json!({"RUNNER": "llama-server", "MODEL_FILE": LOST}))]);
    for rel in beside {
        shelves.is_free(rel, "negative: an engine the program knows says which files it reads");
    }
}

/// A model of safetensors is its folder whole (#768), and its library may be gone: the machine's copy of the weights a build names stayed, and the config beside
/// them went first. The library keeps such a folder whole, and so does the machine. A GGUF is a model by itself.
#[test]
fn a_copy_of_what_lay_beside_the_weights_a_build_names_stays() {
    let shelves = Shelves::new("beside-weights");
    let (folder, gguf) = ("Lost/maker/vocoder", "Lost/maker/Q4");
    let reads =
        |config: Value| shelves.assemblies(&[("c22000", json!({"RUNNER": "llama", "MODEL_FILE": HELD})), ("c22001", config)]);
    for config in [
        json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--draft $SHELF/maker/vocoder/model.safetensors"}),
        json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--draft ../vocoder/model.safetensors --top-k 1"}),
        json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--draft /mnt/models/{folder}/model.safetensors")}),
        json!({"RUNNER": "llama-server", "MMPROJ_FILE": format!("{folder}/model.safetensors")}),
        json!({"RUNNER": "vllm", "MODEL_FILE": folder}),
    ] {
        reads(config.clone());
        for file in ["model.safetensors", "config.json", "more/words.txt"] {
            let said = shelves.word(&format!("{folder}/{file}"));
            assert_eq!(said, (Unpaired::Needed.word().to_string(), json!(["box:c22001"])), "{file}: {config}");
        }
        for rel in ["Lost/maker/vocoder-2/config.json", "Lost/maker/config.json"] {
            shelves.is_free(rel, &format!("negative: it lay in no folder of the weights: {config}"));
        }
    }
    reads(json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--draft $SHELF/maker/Q4/lost-Q4.gguf --log {folder}/x.log")}));
    for rel in [format!("{gguf}/config.json"), format!("{folder}/config.json")] {
        shelves.is_free(&rel, "negative: a file that is a model by itself, and one that is no weights");
    }
}

/// A build whose line names the copy of a table in a home folder (#768): the table itself is told by its name, and so is the machine's copy of it when no
/// library has it. The format was known by the engine ID alone; a row that forgets it takes nothing from the copy, though the line says no folder.
#[test]
fn a_copy_of_a_file_its_line_names_elsewhere_stays() {
    let table = "Lost-table/maker/Q4/Lost-table-Q4.tile";
    let shelves = Shelves::new("told-by-name");
    shelves.assemblies(&[("c22001", json!({"RUNNER": "seer", "MODEL_FILE": HELD}))]);
    for (said, formats) in [
        ("/home/user/tables/Lost-table-Q4.tile", vec!["tile".to_string()]),
        ("/home/user/tables/Lost-table-Q4.tile", Vec::new()),
        ("Lost-table-Q4.tile", Vec::new()),
    ] {
        let line = json!({"command": format!("serve --model {{model}} --port {{port}} --ngram-table {said}")});
        let row =
            json!({"number": "E1", "name": null, "engine": "seer", "version": {"kind": "none"}, "place": 1, "launch": line});
        shelves.app.admin.saving(|doc| doc.insert("engineIds".to_string(), json!({"next": 2, "ids": [row]})));
        shelves.app.runners.id_formats(formats.clone());
        assert_eq!(shelves.word(table), (Unpaired::Needed.word().to_string(), json!(["box:c22001"])), "{said}, {formats:?}");
        shelves.is_free("Lost-table/maker/Q8/Lost-table-Q8.tile", "negative: another name");
    }
}

/// The look over the libraries takes seconds, and somebody saves an assembly meanwhile: who needs the copy is asked after it.
#[test]
fn an_assembly_saved_while_the_libraries_are_read_keeps_the_copy() {
    let shelves = Shelves::new("meanwhile");
    // Looked at just now: no look of its own goes on beside the question.
    StoreRegistry::of(&shelves.app).library_files(false, true);
    shelves.is_free(LOST, "negative: nobody reads it");
    let pipe = shelves.library.join(StoreProbe::SAYS);
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    let word = std::thread::scope(|scope| {
        let asked = scope.spawn(|| shelves.word(LOST));
        // The pipe opens once the look has come to this library, and the look goes on once it is written.
        let mut look = std::fs::File::options().write(true).open(&pipe).unwrap();
        shelves.assemblies(&[("c22001", json!({"RUNNER": "llama", "MODEL_FILE": LOST}))]);
        let read = json!({"ok": true, "exists": true, "marker": {"id": "lib-a"}, "trace": "nowhere"});
        look.write_all(read.to_string().as_bytes()).unwrap();
        drop(look);
        asked.join().unwrap()
    });
    assert_eq!(word, (Unpaired::Needed.word().to_string(), json!(["box:c22001"])));
}

#[test]
fn a_library_that_falls_away_takes_back_what_was_said() {
    let shelves = Shelves::new("falls-away");
    shelves.is_free(LOST, "read a moment ago");
    std::fs::remove_file(shelves.library.join(MARKER_NAME)).unwrap();
    shelves.stays(Unpaired::Unknown, LOST, "asked again before the copy goes, with the library's last look a moment old");
}

#[test]
fn a_file_of_the_library_stands_for_other_bytes_only_once_it_lies_there_whole_and_at_rest() {
    let shelves = Shelves::new("beside");
    let free = Some(Unpaired::GoesFirst.word().to_string());
    let unknown = Some(Unpaired::Unknown.word().to_string());
    assert_eq!(shelves.beside(HELD), free, "an hour old, in the models folder");
    shelves.clock.pass(10);
    shelves.written_ago(HELD, 599);
    assert_eq!(shelves.beside(HELD), unknown, "it may still be on its way into the library");
    shelves.written_ago(HELD, 601);
    assert_eq!(shelves.beside(HELD), free);
    std::fs::File::options()
        .write(true)
        .open(shelves.app.models_dir().join(HELD))
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs_f64(shelves.app.now() + 60.0))
        .unwrap();
    assert_eq!(shelves.beside(HELD), unknown, "a time that has not come says nothing");
    let moved = Shelves::after("beside-moved", 300);
    let of_long_ago = SystemTime::now() - Duration::from_secs(7200);
    std::fs::File::options().write(true).open(moved.app.models_dir().join(HELD)).unwrap().set_modified(of_long_ago).unwrap();
    assert_eq!(moved.beside(HELD), unknown, "a file put there 5 minutes ago with its time of writing kept");
    moved.clock.pass(310);
    assert_eq!(moved.beside(HELD), free);
}

/// The settings of a model, its table of words, a small pack: nothing in such a file says how long it should be. A start takes it for another version of the
/// machine's once it lies there as it is, and is not to be told so of weights that are cut short, whatever their name.
#[test]
fn a_small_file_without_a_header_is_settled_once_it_lies_at_rest() {
    let shelves = Shelves::new("settled");
    let whole = std::fs::read(shelves.app.models_dir().join(HELD)).unwrap();
    let cases: [(&str, &[u8], bool, &str); 10] = [
        ("config.json", br#"{"layers": 4}"#, true, "it reads to its end"),
        ("cut.json", br#"{"layers": 4, "#, false, "it is cut short"),
        ("two.json", br#"{"layers": 4} {"#, false, "something is written after its end"),
        ("empty.json", b"", false, "it has just been made"),
        ("merges.txt", b"a b\nb c\n", true, "a table of words"),
        ("empty.txt", b"", false, "it has just been made"),
        ("small.strata", b"a pack", true, "a pack of an engine"),
        ("cut.gguf", b"GG", false, "a model has a header to prove itself by"),
        ("cut.safetensors", b"weights", false, "so have these weights"),
        ("renamed.bin", &whole[..BYTES / 2], false, "the first half of a model under another name"),
    ];
    for (name, bytes, settled, why) in cases {
        let rel = format!("Notes/maker/BF16/{name}");
        let at = shelves.app.models_dir().join(&rel);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, bytes).unwrap();
        assert_eq!(shelves.is_settled(&rel), settled, "{name}: {why}");
    }
    let note = "Notes/maker/BF16/merges.txt";
    let alone = asked(&shelves.app, &format!("?path={note}"));
    assert!(!alone.head.contains("X-Caravan-Settled"), "nobody asked about a copy: {}", alone.head);
    assert_eq!(shelves.beside(note).as_deref(), Some(Unpaired::Unknown.word()), "making room is told what it was told before");
    assert!(!shelves.is_settled(HELD), "a whole model has a word of its own");

    shelves.clock.pass(10);
    shelves.written_ago(note, 599);
    assert!(!shelves.is_settled(note), "it may still be written there");
    shelves.written_ago(note, 601);
    assert!(shelves.is_settled(note));
}

/// What is bigger than a note is weights: with no header, nobody can tell half of them from the whole.
#[test]
fn a_big_file_without_a_header_is_never_settled() {
    let shelves = Shelves::new("settled-big");
    let rel = "Notes/maker/BF16/weights.bin";
    let file = put(&shelves.app.models_dir(), rel, 1, b'w');
    for (bytes, settled) in [(64 << 20, true), ((64 << 20) + 1, false)] {
        std::fs::File::options().write(true).open(&file).unwrap().set_len(bytes).unwrap();
        assert_eq!(shelves.is_settled(rel), settled, "{bytes} bytes");
    }
}

/// The pages keep what a header says by the file's path, its bytes and the second it was written at. A file put in its place may have them all: before a copy
/// goes, the file is read as it lies there now.
#[test]
fn a_file_put_in_place_of_a_whole_one_is_read_itself() {
    let shelves = Shelves::new("read-itself");
    let at = shelves.app.models_dir().join(HELD);
    let written = at.metadata().unwrap().modified().unwrap();
    assert_eq!(shelves.beside(HELD).as_deref(), Some(Unpaired::GoesFirst.word()), "a whole one");
    std::fs::write(&at, [0; BYTES]).unwrap();
    std::fs::File::options().write(true).open(&at).unwrap().set_modified(written).unwrap();
    assert_eq!(shelves.beside(HELD).as_deref(), Some(Unpaired::Unknown.word()), "zeros of the same length and time");
}

/// Two files change places under one name, and an answer is of one of them: its word, its digest and its bytes. A whole file that was put there just now, and a damaged one of long ago: whichever
/// of the two lies there when, no whole file of long ago does.
#[test]
fn an_answer_is_of_one_file_whatever_takes_its_name_meanwhile() {
    let shelves = Shelves::new("one-file");
    let (at, next) = (shelves.app.models_dir().join(HELD), shelves.folder.path.join("next"));
    let [whole, fresh, damaged] = ["whole", "fresh", "damaged"].map(|name| shelves.folder.path.join(name));
    std::fs::copy(&at, &whole).unwrap();
    std::fs::copy(&at, &fresh).unwrap();
    std::fs::write(&damaged, [0; BYTES]).unwrap();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs_f64(shelves.app.now());
    std::fs::File::options().write(true).open(&fresh).unwrap().set_modified(now).unwrap();
    let digests = [&whole, &damaged].map(|file| Sha256::of(&std::fs::read(file).unwrap()));
    // A file of its own each time: one that has two names is told by the other of them on a Mac.
    let put = |file: &Path| {
        std::fs::copy(file, &next).unwrap();
        let written = file.metadata().unwrap().modified().unwrap();
        std::fs::File::options().write(true).open(&next).unwrap().set_modified(written).unwrap();
        std::fs::rename(&next, &at).unwrap();
    };
    for (other, name) in [(&fresh, "a whole one of just now"), (&whole, "a whole one of long ago")] {
        put(&damaged);
        let asked = AtomicBool::new(false);
        let answers: Vec<Answer> = std::thread::scope(|scope| {
            scope.spawn(|| {
                while !asked.load(Ordering::Relaxed) {
                    put(other);
                    put(&damaged);
                }
            });
            let (mut answers, mut were_sent) = (Vec::new(), [false; 2]);
            while answers.len() < 500 || were_sent != [true; 2] {
                assert!(answers.len() < 5_000, "{name}: one of the two never lay there");
                let answer = shelves.asks(HELD, BYTES);
                were_sent[usize::from(answer.body == b"G")] = true;
                answers.push(answer);
            }
            asked.store(true, Ordering::Relaxed);
            answers
        });
        for answer in &answers {
            // The one byte that was sent tells which of the two it is.
            let is_model = answer.body == b"G";
            let is_old = other == &whole || !is_model;
            let digest = if is_model { &digests[0] } else { &digests[1] };
            assert_eq!(said_by(answer, "X-Caravan-Pieces").as_ref(), is_old.then_some(digest), "{name}: {}", answer.head);
            let word = if is_old && is_model { Unpaired::GoesFirst } else { Unpaired::Unknown };
            assert_eq!(said_by(answer, "X-Caravan-Unpaired").as_deref(), Some(word.word()), "{name}: {}", answer.head);
        }
    }
}

/// Whoever clears a place holds a copy as long as the library's file, and asks whether the two are one file. Room for a file is often taken before its bytes come, and a disk may lose some.
#[test]
fn a_file_as_long_as_the_copy_says_the_digest_of_its_pieces_once_it_lies_at_rest() {
    let shelves = Shelves::new("pieces");
    let rel = "Big/maker/BF16/weights.bin";
    let bytes: Vec<u8> = (0..1_048_583_u32).map(|at| (at % 251) as u8).collect();
    let at = shelves.app.models_dir().join(rel);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, &bytes).unwrap();
    // Where the pieces lie is written out: a scout of another release reads the same places of its copy.
    let places = [0, 140_435, 280_870, 421_305, 561_741, 702_176, 842_611, 983_047];
    let pieces: Vec<u8> = places.iter().flat_map(|from| bytes[*from..*from + 65536].to_vec()).collect();
    let digest = Some(Sha256::of(&pieces));
    let says = |copy: usize| (shelves.says(rel, copy, "X-Caravan-Pieces"), shelves.says(rel, copy, "X-Caravan-At-Rest"));
    assert_eq!(says(bytes.len()), (digest.clone(), Some("yes".to_string())));
    for copy in [bytes.len() - 1, bytes.len() + 1, 0] {
        assert_eq!(says(copy), (None, Some("yes".to_string())), "a copy of {copy} bytes is no copy of this file");
    }
    let whole = std::fs::read(shelves.app.models_dir().join(HELD)).unwrap();
    assert_eq!(shelves.says(HELD, BYTES, "X-Caravan-Pieces"), Some(Sha256::of(&whole)), "a short file is read whole");
    let alone = asked(&shelves.app, &format!("?path={HELD}"));
    for field in ["X-Caravan-Pieces", "X-Caravan-At-Rest"] {
        assert!(!alone.head.contains(field), "nobody asked about a copy: {}", alone.head);
    }

    shelves.clock.pass(10);
    shelves.written_ago(rel, 599);
    assert_eq!(says(bytes.len()), (None, Some("no".to_string())), "it may still be written there");
    shelves.written_ago(rel, 601);
    assert_eq!(says(bytes.len()), (digest, Some("yes".to_string())));
}

/// A copy with no pair stays, whoever clears the place, and it is all one to them what may become of it: the libraries are not read to their end for that. Where one of them did not answer when it
/// was last looked at, nobody can say that it has no such file.
#[test]
fn who_asks_for_the_pair_alone_hears_at_once_that_there_is_none() {
    let shelves = Shelves::new("pair-only");
    let says = |rel: &str| {
        let answer = asked(&shelves.app, &format!("?path={rel}&copyBytes={BYTES}&pairOnly=1"));
        assert_eq!(answer.status, 404, "{}", answer.head);
        let body: Value = serde_json::from_slice(&answer.body).unwrap();
        (body["ok"].clone(), body["unpaired"].clone(), body["neededBy"].clone())
    };
    let is_none = (json!(false), Value::Null, Value::Null);
    let is_untold = (json!(false), json!("unknown"), Value::Null);
    assert_eq!(says(LOST), is_none);
    let answers_so = |answer: Value| std::fs::write(shelves.library.join(StoreProbe::SAYS), answer.to_string()).unwrap();
    answers_so(json!({"ok": false, "timeout": true, "error": "no answer in 8 s"}));
    assert_eq!(shelves.word(LOST).0, "unknown", "who looks for room has the library read this very moment");
    assert_eq!(says(LOST), is_none, "it answered a moment ago");
    let listed = |more: u64| json!({"ok": true, "exists": true, "writable": true, "marker": {"id": "lib-a"}, "entries": [], "entriesMore": more});
    for (answer, said, why) in [
        (json!({"ok": false, "timeout": true, "error": "no answer in 8 s"}), &is_untold, "it did not answer"),
        (listed(3), &is_untold, "it has files nobody listed"),
        (listed(0), &is_none, "negative: it was listed to its end"),
    ] {
        answers_so(answer);
        StoreRegistry::of(&shelves.app).forget_every();
        assert_eq!(says(LOST), *said, "{why}");
    }
    let there = shelves.asks(HELD, BYTES).head;
    let pair = asked_with(&shelves.app, &format!("?path={HELD}&copyBytes={BYTES}&pairOnly=1"), {
        let mut fields = Headers::new();
        fields.push("Range", "bytes=0-0");
        fields
    });
    assert_eq!(pair.head, there, "a file that is there is answered as ever");
}

/// A machine puts a file of a name nobody else has into its folder of copies and asks about it. Wherever a library of this controller has that file, the copies of that machine are the library's own
/// files; the models folder has no mark to tell it by.
#[test]
fn a_folder_of_copies_is_known_by_a_file_that_was_put_into_it() {
    let shelves = Shelves::new("probe");
    let name = CopiesProbe::named("0f3a");
    let says = || {
        let answer = asked(&shelves.app, &format!("?path={name}&copyBytes=0"));
        if answer.status != 404 {
            return answer.status.to_string();
        }
        let body: Value = serde_json::from_slice(&answer.body).unwrap();
        let word = body["unpaired"].as_str().unwrap();
        if body["holdsLibrary"] == json!(true) { format!("{word}, and holds it") } else { word.to_string() }
    };
    let models = shelves.app.models_dir();
    let put_at = |folder: PathBuf| {
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(&name);
        std::fs::write(&file, b"").unwrap();
        let said = says();
        std::fs::remove_file(file).unwrap();
        said
    };
    assert_eq!(says(), "goes-first", "it lies on that machine alone");
    assert_eq!(put_at(models.clone()), "200", "the models folder is the folder of the copies");
    for (folder, what) in [
        (models.join("copies/of/box"), "under the models folder"),
        (shelves.library.clone(), "at the top of a library"),
        (shelves.library.join("copies"), "in a library"),
    ] {
        assert_eq!(put_at(folder), "moved", "{what}");
    }
    assert_eq!(put_at(models.join(".cache/copies")), "goes-first", "a library has nothing in a folder that is hidden");
    for above in models.ancestors().skip(1).take(2) {
        assert_eq!(put_at(above.to_path_buf()), "goes-first, and holds it", "the models folder lies in the folder of the copies");
    }
    shelves.assemblies(&[]);
    assert_eq!(says(), "goes-first", "no assembly is asked about");

    let closed = models.join("closed");
    std::fs::create_dir_all(&closed).unwrap();
    std::fs::set_permissions(&closed, PermissionsExt::from_mode(0o000)).unwrap();
    assert_eq!(says(), "goes-first", "what this controller may not read it gives to nobody");
    std::fs::set_permissions(&closed, PermissionsExt::from_mode(0o755)).unwrap();

    let is_silent = json!({"ok": false, "timeout": true, "error": "no answer in 8 s"}).to_string();
    std::fs::write(shelves.library.join(StoreProbe::SAYS), &is_silent).unwrap();
    assert_eq!(says(), "goes-first", "a library has its mark, and that machine sees it by itself");
    std::fs::write(models.join(StoreProbe::SAYS), &is_silent).unwrap();
    assert_eq!(says(), "unknown", "the models folder has none");
}

/// Issue #763: the words of an assembly may say more steps up than are taken in one text. A folder said behind them was nobody's, and its last copy went.
#[test]
fn a_copy_stays_for_an_assembly_whose_words_are_not_read_to_their_end() {
    let shelves = Shelves::new("unread");
    let words = |steps: usize, folder: &str| {
        let up = "/..".repeat(steps);
        shelves.assemblies(&[(
            "c22001",
            json!({"RUNNER": "llama", "MODEL_FILE": HELD, "EXTRA_ARGS": format!("--log /a{up} --models-dir /mnt/models/{folder}/x/../maker/Q4")}),
        )]);
        shelves.word(LOST)
    };
    let stays = (Unpaired::Needed.word().to_string(), json!(["box:c22001"]));
    for steps in [0, 3, 300, 33_000] {
        assert_eq!(words(steps, "Lost"), stays, "behind {steps} steps up");
    }
    let nobody = (Unpaired::GoesFirst.word().to_string(), json!([]));
    assert_eq!(words(3, "Other"), nobody, "negative: words that are read, and name another folder");
}

/// A damaged file of the library is no other model, and the copy may be the last whole one. Another file is one that proves it is all there:
/// a GGUF by the places of its tensors, a safetensors file by its length. Of any other nobody can tell.
#[test]
fn only_a_file_that_proves_it_is_whole_stands_for_a_copy() {
    let shelves = Shelves::new("whole");
    let word = |rel: &str, bytes: &[u8]| {
        let at = shelves.app.models_dir().join(rel);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, bytes).unwrap();
        shelves.beside(rel)
    };
    let (free, unknown) = (Some(Unpaired::GoesFirst.word().to_string()), Some(Unpaired::Unknown.word().to_string()));
    let whole = std::fs::read(shelves.app.models_dir().join(HELD)).unwrap();
    let tensors = safetensors(1000);
    assert_eq!(word("Whole/a.gguf", &whole), free);
    assert_eq!(word("Whole/a.safetensors", &tensors), free);
    for cut in [1, 4, 23, 24, 60, 100, BYTES - 1] {
        assert_eq!(word(&format!("Cut/{cut}.gguf"), &whole[..cut]), unknown, "a GGUF cut at {cut} of {BYTES}");
    }
    assert_eq!(word("Two/a.gguf", &gguf(&[(1024, 0), (1024, 4096)], 8192)), free, "two tensors, one after another");
    for (why, bytes) in [
        ("a GGUF whose tensor lies past its end", gguf(&[(1024, 1 << 20)], 192)),
        ("two tensors over one place: the bytes of one of them are nowhere", gguf(&[(1024, 0), (1024, 0)], 4096)),
        ("a place between two tensors that is nobody's", gguf(&[(1024, 0), (1024, 8192)], 12288)),
        ("a list of tensors that is all zeros", [&whole[..24], &[0; 40], &whole[64..]].concat()),
    ] {
        assert_eq!(word("Two/a.gguf", &bytes), unknown, "{why}");
    }
    for cut in [1, 8, 40, tensors.len() - 1000, tensors.len() - 1] {
        assert_eq!(word(&format!("Cut/{cut}.safetensors"), &tensors[..cut]), unknown, "a safetensors file cut at {cut}");
    }
    let zeroed = |whole: &[u8]| [vec![0; 64], whole[64..].to_vec()].concat();
    assert_eq!(word("Zeros/a.gguf", &zeroed(&whole)), unknown, "zeros in place of its beginning, of the same length");
    assert_eq!(word("Zeros/a.safetensors", &zeroed(&tensors)), unknown);
    for (part, bytes, expected) in
        [(1, &tensors[..], &free), (2, &tensors[..tensors.len() / 2], &unknown), (3, &tensors[..], &free)]
    {
        let rel = format!("Folder/maker/BF16/model-0000{part}-of-00003.safetensors");
        assert_eq!(&word(&rel, bytes), expected, "a folder with one part cut: {rel}");
    }
    let pack = basalt_pack(&json!({"general.architecture": "qwen4exp"}), &[("dense", 100)]);
    for (rel, bytes) in
        [("Folder/config.json", &b"{}"[..]), ("Folder/README.md", b"words"), ("Pack/a.basalt", &pack), ("a.bin", b"PK")]
    {
        assert_eq!(word(rel, bytes), unknown, "{rel}: nothing in it says that it is all there");
    }
}

/// A safetensors file of one tensor of so many bytes.
fn safetensors(data: usize) -> Vec<u8> {
    let table =
        json!({"__metadata__": {"format": "pt"}, "w": {"dtype": "U8", "shape": [data], "data_offsets": [0, data]}}).to_string();
    [(table.len() as u64).to_le_bytes().to_vec(), table.into_bytes(), vec![7; data]].concat()
}
