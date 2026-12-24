//! What the controller says of a machine's copy (issue #763). The one thing here that can cost the owner a model is a word that lets the last copy of it
//! go: every doubt below is a case of its own, and each has the same copy beside it, asked with the doubt gone.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a helper of a test may stop where it found something wrong"
)]

use super::super::checkpoints::tests::{Answer, asked, asked_with, put};
use super::super::store_probe::{MARKER_NAME, StoreProbe};
use super::*;
use crate::tests::{HandClock, TestApp, TestFolder, basalt_pack, gguf_file};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use wire::{Headers, Percent};

/// A model nobody has but the machine that asks.
const LOST: &str = "Lost/maker/Q4/lost-Q4.gguf";
const HELD: &str = "Held/maker/Q4/held-Q4.gguf";
const BYTES: usize = 2048;

/// A controller with a model in its models folder and another in a library, an hour after both were written.
struct Shelves {
    _folder: TestFolder,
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
        let shelves = Self { _folder: folder, clock, app, library };
        shelves.marked("lib-a");
        shelves.app.admin.saving(|doc| {
            let row = json!({"id": "lib-a", "name": "NAS", "path": shelves.library.to_string_lossy()});
            doc.insert("modelStores".to_string(), json!([row]));
        });
        shelves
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
        assert_eq!(self.word(rel), (MachineCopy::FREE.word().to_string(), json!([])), "{why}");
    }

    fn stays(&self, word: Unpaired, rel: &str, why: &str) {
        assert_eq!(self.word(rel).0, word.word(), "{why}");
    }
}

/// A model file that is all there, of `BYTES`.
fn put_whole(root: &Path, rel: &str) -> PathBuf {
    let at = root.join(rel);
    gguf_file(&at, &[("general.architecture", json!("llama"))], &[("w", 0)], 64);
    std::fs::File::options().write(true).open(&at).unwrap().set_len(BYTES as u64).unwrap();
    at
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

#[test]
fn a_copy_of_a_file_no_library_has_and_nobody_reads_is_free() {
    let shelves = Shelves::new("free");
    shelves.assemblies(&[("c22001", json!({"RUNNER": "llama", "MODEL_FILE": HELD}))]);
    shelves.is_free(LOST, "every library was read, none has it, and no assembly names it");
    for unread in ["many", "-1", "1.5"] {
        let parsed = Parsed::of(&format!("/api/models/download?path={LOST}&copyBytes={unread}"));
        let refused = MachineCopy::asked(&shelves.app, &parsed, LOST).err().map(|error| error.status);
        assert_eq!(refused, Some(400), "a copy of no known size is no question: {unread:?}");
    }
}

/// A controller just started has not looked at its libraries yet, and its door gives no file of theirs until it has.
#[test]
fn a_library_nobody_looked_at_yet_has_its_file_all_the_same() {
    let shelves = Shelves::new("not-looked-at");
    let there = "Other/maker/Q8/other-Q8.gguf";
    shelves.stays(Unpaired::Unknown, there, "the door has no file for it, and it lies there");
    StoreRegistry::of(&shelves.app).library_files(false, true);
    assert_eq!(shelves.beside(there), Some(MachineCopy::FREE.word().to_string()), "looked at");
}

/// The rule deletes the last copy of a model, so it goes out held: the machines show what it would take, and take nothing by it.
/// Let go by `MachineCopy::FREE` once the list of a live machine was read (issue #763).
#[test]
fn for_now_such_copies_wait() {
    assert_eq!(MachineCopy::FREE, Unpaired::Waits);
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
        shelves.assemblies(&[]);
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
    let free = Some(MachineCopy::FREE.word().to_string());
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
    let (free, unknown) = (Some(MachineCopy::FREE.word().to_string()), Some(Unpaired::Unknown.word().to_string()));
    let gguf = std::fs::read(shelves.app.models_dir().join(HELD)).unwrap();
    let tensors = safetensors(1000);
    assert_eq!(word("Whole/a.gguf", &gguf), free);
    assert_eq!(word("Whole/a.safetensors", &tensors), free);
    for cut in [1, 4, 23, 24, 60, 100] {
        assert_eq!(word(&format!("Cut/{cut}.gguf"), &gguf[..cut]), unknown, "a GGUF cut inside its header, at {cut}");
    }
    assert_eq!(word("Cut/data.gguf", &cut_short()), unknown, "a GGUF whose tensors end past its end");
    for cut in [1, 8, 40, tensors.len() - 1000, tensors.len() - 1] {
        assert_eq!(word(&format!("Cut/{cut}.safetensors"), &tensors[..cut]), unknown, "a safetensors file cut at {cut}");
    }
    let zeroed = |whole: &[u8]| [vec![0; 64], whole[64..].to_vec()].concat();
    assert_eq!(word("Zeros/a.gguf", &zeroed(&gguf)), unknown, "zeros in place of its beginning, of the same length");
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

/// A GGUF whose one tensor lies past the end of the file.
fn cut_short() -> Vec<u8> {
    let mut out = b"GGUF".to_vec();
    let mut number = |value: u64, wide: bool| {
        if wide { out.extend(value.to_le_bytes()) } else { out.extend((value as u32).to_le_bytes()) }
    };
    number(3, false);
    number(1, true);
    number(0, true);
    number(1, true);
    out.push(b'w');
    for (value, wide) in [(1, false), (1024, true), (0, false), (1 << 20, true)] {
        if wide { out.extend((value as u64).to_le_bytes()) } else { out.extend((value as u32).to_le_bytes()) }
    }
    out.resize(256, 0);
    out
}
