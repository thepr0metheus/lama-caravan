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
        let answer = self.asks(rel, BYTES);
        assert_eq!(answer.status, 206, "{rel}: {}", answer.head);
        let line = answer.head.lines().find_map(|line| line.strip_prefix("X-Caravan-Unpaired: "));
        line.map(str::to_string)
    }

    fn is_free(&self, rel: &str, why: &str) {
        assert_eq!(self.word(rel), (Unpaired::GoesFirst.word().to_string(), json!([])), "{why}");
    }

    fn stays(&self, word: Unpaired, rel: &str, why: &str) {
        assert_eq!(self.word(rel).0, word.word(), "{why}");
    }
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
    let touched = |rel: &str, seconds: u64| {
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs_f64(shelves.app.now()) - Duration::from_secs(seconds);
        std::fs::File::options().write(true).open(shelves.app.models_dir().join(rel)).unwrap().set_modified(at).unwrap();
    };
    touched(HELD, 599);
    assert_eq!(shelves.beside(HELD), unknown, "it may still be on its way into the library");
    touched(HELD, 601);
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

/// A whole file that was put there just now, and a damaged one of long ago: whichever of the two lies there when, no whole file of long ago does.
#[test]
fn the_file_that_is_whole_and_the_one_that_is_at_rest_are_one() {
    let shelves = Shelves::new("one-file");
    let (at, next) = (shelves.app.models_dir().join(HELD), shelves.folder.path.join("next"));
    let [fresh, damaged] = ["fresh", "damaged"].map(|name| shelves.folder.path.join(name));
    std::fs::copy(&at, &fresh).unwrap();
    std::fs::write(&damaged, [0; BYTES]).unwrap();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs_f64(shelves.app.now());
    std::fs::File::options().write(true).open(&fresh).unwrap().set_modified(now).unwrap();
    let copy = MachineCopy { app: &shelves.app, rel: HELD.to_string(), bytes: BYTES as u64 };
    assert_eq!(copy.beside(&at), Unpaired::GoesFirst, "negative: a whole one of long ago");
    let put = |file: &Path| {
        std::fs::hard_link(file, &next).unwrap();
        std::fs::rename(&next, &at).unwrap();
    };
    put(&damaged);
    let asked = AtomicBool::new(false);
    let wrong = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !asked.load(Ordering::Relaxed) {
                put(&fresh);
                put(&damaged);
            }
        });
        let wrong = (0..2000).filter(|_| copy.beside(&at) != Unpaired::Unknown).count();
        asked.store(true, Ordering::Relaxed);
        wrong
    });
    assert_eq!(wrong, 0, "of 2000 answers");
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
