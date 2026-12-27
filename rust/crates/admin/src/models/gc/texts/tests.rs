//! A file a build names in a text, and not in a field that holds a path of the library (#758). The clean-up read the fields alone, and offered
//! to delete the file under the build that reads it.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "a helper of a test may stop where it found something wrong")]

use super::super::tests::{cells, controller, controller_at, put, refused, topology};
use super::*;
use crate::domain::runner::MODELS_ROOT;
use crate::store::topology::Topology;

/// A model's reader of pictures, as most makers name one.
pub(super) const SIGHT: &str = "Talk-2B-GGUF/maker/default/mmproj-F16.gguf";
/// Another model's, of the same name.
pub(super) const OTHER: &str = "Other-9B-GGUF/maker/default/mmproj-F16.gguf";
/// A path with spaces in it.
pub(super) const SPACED: &str = "Small Talk/maker/default/see me.gguf";
/// A model in two parts.
pub(super) const HALVES: [&str; 2] =
    ["Talk-2B-GGUF/maker/Q4_K_M/talk-00001-of-00002.gguf", "Talk-2B-GGUF/maker/Q4_K_M/talk-00002-of-00002.gguf"];
/// A model that is a folder.
pub(super) const FOLDER: &str = "Talk-2B/maker/default";

/// A controller whose models folder holds them all.
pub(super) fn library(name: &str) -> (crate::tests::TestFolder, std::sync::Arc<App>) {
    let (folder, app) = controller(name);
    for rel in [SIGHT, OTHER, SPACED, HALVES[0], HALVES[1]] {
        put(&app, rel, b"weights");
    }
    put(&app, &format!("{FOLDER}/config.json"), br#"{"architectures": ["TalkForCausalLM"]}"#);
    put(&app, &format!("{FOLDER}/model.safetensors"), b"weights");
    (folder, app)
}

/// What the clean-up does not offer: the paths it says a build needs.
fn needed(app: &App) -> Vec<String> {
    let said = ModelGc::of(app).list_unused();
    let rows = said["files"].as_array().unwrap();
    let mut held: Vec<String> =
        rows.iter().filter(|row| row["referenced"] == true).map(|row| row["path"].as_str().unwrap().to_string()).collect();
    for row in rows {
        let named = !row["referencedBy"].as_array().unwrap().is_empty();
        assert_eq!(row["referenced"], named, "what is needed says who needs it: {row}");
    }
    held.sort();
    held
}

/// What one build of `config` on a machine nobody heard of needs.
pub(super) fn needed_by(app: &App, config: Value) -> Vec<String> {
    topology(app, &[("box", 1, config)], json!({}));
    needed(app)
}

/// Own words name their file however they write its path: from the root of the machine, whatever folder it reads the library under, after a
/// space or a `=`, in quotes, on the fast disk, from the library's root, in a list. A part of a split model names every part.
#[test]
fn own_words_name_their_file_however_they_write_its_path() {
    let (_folder, app) = library("texts-own-words");
    for (words, want) in [
        (format!("--mmproj /mnt/models/{SIGHT}"), &[SIGHT][..]),
        (format!("--mmproj /mnt/models/{SIGHT} --top-k 40"), &[SIGHT]),
        (format!("--mmproj=/mnt/models/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj \"/mnt/models/{SIGHT}\""), &[SIGHT]),
        (format!("--mmproj='/mnt/models/{SIGHT}'"), &[SIGHT]),
        (format!("--mmproj \"/mnt/my models/{SPACED}\""), &[SPACED]),
        (format!("--mmproj /mnt/models/{}", SPACED.replace(' ', "\\ ")), &[SPACED]),
        (format!("--mmproj {SIGHT}"), &[SIGHT]),
        (format!("--mmproj=./{SIGHT}"), &[SIGHT]),
        (format!("--mmproj /{SIGHT}"), &[SIGHT]),
        (format!("--mmproj /home/user/llama-model-cache/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj ~/llama-model-cache/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj $HOME/llama-model-cache/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj {MODELS_ROOT}/{SIGHT}"), &[SIGHT]),
        (format!("--mmproj /mnt//models/./{}", SIGHT.replace("/maker/", "/./maker//")), &[SIGHT]),
        (format!("--mmproj {}", SIGHT.replace("/maker/", "/./maker//")), &[SIGHT]),
        (format!("--mmproj /mnt/models/{SIGHT} --lora /mnt/models/{OTHER}"), &[OTHER, SIGHT]),
        (format!("--lora-scaled /mnt/models/{SIGHT}:0.5,/mnt/models/{OTHER}:1"), &[OTHER, SIGHT]),
        (format!("--model-draft /mnt/models/{}", HALVES[0]), &HALVES),
        (format!("--model-draft /mnt/models/{}", HALVES[1]), &HALVES),
        (format!("--mmproj '/mnt/models/{SIGHT}"), &[SIGHT]),
        (format!("--tokenizer {FOLDER}"), &[FOLDER]),
        (format!("--tokenizer /mnt/models/{FOLDER}"), &[FOLDER]),
        (format!("--tokenizer /mnt/models/{FOLDER}/"), &[FOLDER]),
        (format!("--tokenizer /mnt/models/{FOLDER}/tokenizer.json"), &[FOLDER]),
    ] {
        assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words})), want, "{words}");
    }
}

/// A build whose field names one file and whose own words name another needs both: its server reads the one its words say last, and the
/// words may go tomorrow. One file named twice is named by one build once.
#[test]
fn a_file_of_the_field_is_kept_beside_another_of_the_own_words() {
    let (_folder, app) = library("texts-both");
    let both = |words: &str| {
        let config = json!({"RUNNER": "llama-server", "MMPROJ_FILE": SIGHT, "OFFLOAD_MMPROJ": "1", "EXTRA_ARGS": words});
        needed_by(&app, config)
    };
    assert_eq!(both(&format!("--mmproj /mnt/models/{OTHER}")), [OTHER, SIGHT]);
    assert_eq!(both("--no-mmproj-offload"), [SIGHT], "a word of its place names no other file");
    assert_eq!(both(&format!("--mmproj /mnt/models/{SIGHT}")), [SIGHT]);
    let found = ModelGc::of(&app).references();
    assert_eq!(Owners::of(&found).of_file(SIGHT), [format!("box:{}", CellId::of_port(1))]);
}

/// A path is told by whole folders from its end: one that is another file of the machine holds nothing, however much of it is alike, and
/// a name that is no path holds nothing.
#[test]
fn a_path_that_only_looks_like_the_library_s_holds_nothing() {
    let (_folder, app) = library("texts-alike");
    for words in [
        "--mmproj /mnt/models/Talk-2B-GGUF/maker/defaults/mmproj-F16.gguf",
        "--mmproj /mnt/models/Big-Talk-2B-GGUF/maker/default/mmproj-F16.gguf",
        "--mmproj /mnt/models/Talk-2B-GGUF/maker/default/mmproj-F16.gguf.old",
        "--mmproj /mnt/models/Talk-2B-GGUF/maker/default/x-mmproj-F16.gguf",
        "--mmproj /home/user/maker/default/mmproj-F16.gguf",
        "--mmproj /home/user/mmproj-F16.gguf",
        "--model-draft /mnt/models/Talk-2B-GGUF/maker/Q4_K_M/talk-00001-of-00003.gguf",
        "--chat-template-file /mnt/models/Talk-2B-GGUF/maker/default/template.jinja",
        "--alias Talk-2B-GGUF",
        "--hf-repo maker/Talk-2B-GGUF --alias maker/Talk-2B",
        "-hf maker/Talk-2B-GGUF:Q4_K_M --rope-scaling default",
        "--jinja --top-k 40 --tensor-split 1,2,3",
        "",
    ] {
        assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words})), Vec::<String>::new(), "{words}");
    }
}

/// A text that leaves the place of its file open holds every file it may be: one named without its folder, for the process works in a folder
/// nobody says; one in a folder a variable or a pattern stands for; one whose whole path another's ends with, for where the library begins in
/// a path is not known either. A file too many is kept, one too few is a live one deleted.
#[test]
fn a_text_that_leaves_the_place_open_holds_every_file_it_may_be() {
    let (_folder, app) = library("texts-open");
    for (words, want) in [
        ("--mmproj mmproj-F16.gguf", &[OTHER, SIGHT][..]),
        ("--mmproj ./mmproj-F16.gguf", &[OTHER, SIGHT]),
        ("--mmproj default/mmproj-F16.gguf", &[OTHER, SIGHT]),
        ("--mmproj $SIGHT_DIR/mmproj-F16.gguf", &[OTHER, SIGHT]),
        ("--mmproj /mnt/models/Talk-2B-GGUF/maker/Q4_K_M/../default/mmproj-F16.gguf", &[OTHER, SIGHT]),
        ("--mmproj $MODELS/Talk-2B-GGUF/maker/$KIND/mmproj-F16.gguf", &[OTHER, HALVES[0], HALVES[1], SIGHT]),
        ("--mmproj /mnt/models/Talk-2B-GGUF/maker/default/mmproj-*.gguf", &[SIGHT]),
        ("--models-dir /mnt/models/Talk-2B-GGUF", &[HALVES[0], HALVES[1], SIGHT]),
    ] {
        assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words})), want, "{words}");
    }
    let shallow = "maker/default/mmproj-F16.gguf";
    put(&app, shallow, b"weights");
    let words = format!("--mmproj /mnt/models/{SIGHT}");
    assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words})), [SIGHT, shallow]);
}

/// Every mark that parts one word of a text from the next parts a path from its neighbours: the space, a flag's `=`, those of a list, the
/// shell's own. Any other letter is a part of the name.
#[test]
fn a_path_is_parted_from_its_neighbours_by_a_mark_and_by_no_other_letter() {
    let (_folder, app) = library("texts-marks");
    let between =
        |mark: char| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--x{mark}{SIGHT}{mark}y")}));
    for mark in " \t\n=,;:|&(<>]".chars() {
        assert_eq!(between(mark), [SIGHT], "{mark:?}");
    }
    for mark in "){}`[".chars() {
        assert_eq!(between(mark), [OTHER, SIGHT], "{mark:?}: what the shell may put before a folder's name leaves the name open");
    }
    for letter in "-_+@%#~.".chars() {
        assert_eq!(between(letter), Vec::<String>::new(), "negative: {letter:?}");
    }
}

/// A list in square brackets says its last file as it says the others (#768): the bracket is no letter of the name, whether the name stands in quotes or not. A
/// bracket is a pattern of the shell as well, and a folder may be said in one the shell finds by it.
#[test]
fn the_last_file_of_a_list_in_brackets_is_said_too() {
    let (_folder, app) = library("texts-brackets");
    let told = |words: &str| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words}));
    for list in [
        format!("--init [/mnt/models/a.txt,/mnt/models/{SIGHT}]"),
        format!("--init [\"/mnt/models/a.txt\", \"/mnt/models/{SIGHT}\"]"),
        format!("--init ['/mnt/models/{SIGHT}'] --top-k 40"),
        format!("--init {{\"files\": [\"/mnt/models/{SIGHT}\"]}}"),
    ] {
        assert_eq!(told(&list), [SIGHT], "{list}");
    }
    assert_eq!(told(&format!("--init [/mnt/models/{OTHER},/mnt/models/{SIGHT}]")), [OTHER, SIGHT]);
    assert_eq!(told(&format!("--init [/mnt/models/{SIGHT}x]")), Vec::<String>::new(), "negative: another file");
    for root in ["/mnt/models/[kq]x/", "/mnt/{a,b}x/", "`shelf`x/", "$(shelf)x/"] {
        assert_eq!(told(&format!("--models-dir {root}Talk-2B-GGUF")), [HALVES[0], HALVES[1], SIGHT], "{root}");
    }
}

/// A folder may stand right after a value the shell fills in, with no slash between: the value ends with one. In a text that says no slash at all it is the
/// build's too (#768). After a letter of a word, or a pattern of one letter, it is a part of another name.
#[test]
fn a_folder_said_right_after_a_variable_is_in_it() {
    let (_folder, app) = library("texts-no-slash");
    let told = |words: &str| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words}));
    for shelf in ["${SHELF}", "$(shelf)", "`shelf`"] {
        for words in [format!("--models-dir {shelf}Talk-2B-GGUF"), format!("--log /tmp/x --models-dir {shelf}Talk-2B-GGUF")] {
            assert_eq!(told(&words), [HALVES[0], HALVES[1], SIGHT], "{words}");
        }
    }
    assert_eq!(told("--models-dir ${MODEL}maker/Q4_K_M"), HALVES, "by the end of its path");
    assert_eq!(told("--model ${MAKER}default"), [OTHER, SPACED, SIGHT, FOLDER], "a model that is such a folder too");
    for word in ["Talk-2B-GGUF", "${NAME}-Talk-2B-GGUF", "${NAME} Talk-2B-GGUF", "[a,b]Talk-2B-GGUF", "{Talk-2B-GGUF}", "${NAME}"]
    {
        assert_eq!(
            told(&format!("--log /tmp/x --alias {word}")),
            Vec::<String>::new(),
            "negative: {word}: no folder is said before it"
        );
    }
}

/// A folder the shell fills in may be any folder: a variable, a command, a pattern, `.` and `..`. A folder said by its name is that one.
#[test]
fn a_folder_the_shell_fills_in_may_be_any() {
    let (_folder, app) = library("texts-filled");
    let within = |folder: &str| {
        needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--mmproj /mnt/models/{folder}/mmproj-F16.gguf")}))
    };
    for folder in ["$KIND", "${KIND}", "`kind`", "$(cat kind)", "k*", "kin?", "[kq]ind", "{kind,quant}", "kind/..", "../."] {
        assert_eq!(within(folder), [OTHER, SIGHT], "{folder}");
    }
    assert_eq!(within("kind"), Vec::<String>::new(), "negative: a folder of that name, and no such file is the library's");
}

/// A model's folder said to its end is all that lies in it, under whatever root. A name with no root before it is a repository's or a word.
#[test]
fn a_folder_said_to_its_end_names_all_that_lies_in_it() {
    let (_folder, app) = library("texts-roots");
    let told = |words: &str| {
        needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--models-dir {words} --top-k 40")}))
    };
    // The folder the start works in may lie above the library's own, or beside it.
    for root in
        ["/", "/mnt/models/", "~/models/", "$LIB/", "${LIB}/models/", "./", "./models/", "../models/", "../../mnt/models/"]
    {
        for end in ["", "/", "/.", "/*", "/$KIND"] {
            assert_eq!(told(&format!("{root}Talk-2B-GGUF{end}")), [HALVES[0], HALVES[1], SIGHT], "{root}…{end}");
        }
    }
    assert_eq!(told("Talk-2B-GGUF/maker"), [HALVES[0], HALVES[1], SIGHT], "a path from the library's root");
    for (up, want) in [
        ("/mnt/models/Talk-2B-GGUF/maker/..", &[HALVES[0], HALVES[1], SIGHT][..]),
        ("/mnt/models/Talk-2B-GGUF/maker/Q4_K_M/../..", &[HALVES[0], HALVES[1], SIGHT]),
        ("/mnt/models/Talk-2B-GGUF/other/../maker/default/", &[SIGHT, FOLDER]),
        ("Talk-2B-GGUF/other/../maker/default", &[SIGHT, FOLDER]),
        ("~/models/Talk-2B-GGUF/a/b/../../maker/Q4_K_M/$KIND", &HALVES),
        ("\"/mnt/my models/Small Talk/old one/../maker\"", &[SPACED]),
        ("/mnt/models/Small\\ Talk/maker/..", &[SPACED]),
        ("/mnt/models/Talk-2B/other/../maker/default", &[FOLDER]),
        ("own/../words --dir /mnt/models/Talk-2B-GGUF/maker/..", &[HALVES[0], HALVES[1], SIGHT]),
        ("/mnt/models/Talk-2B-GGUF/other/../maker --log ../../own/x", &[HALVES[0], HALVES[1], SIGHT]),
    ] {
        assert_eq!(told(up), want, "a step up on the way (#763), and a folder behind it is known by its end too: {up}");
    }
    let last = json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--models-dir /mnt/models/Talk-2B-GGUF/"});
    assert_eq!(needed_by(&app, last), [HALVES[0], HALVES[1], SIGHT], "the last word of the text");
    for alike in
        ["/mnt/models/Big-Talk-2B-GGUF", "/mnt/models/Talk-2B-GGUF-old", "/mnt/models/Talk-2B-GGUF/other", "maker/Talk-2B-GGUF"]
            .into_iter()
            .chain(["/mnt/models/Talk-2B-GGUF/..x", "/mnt/models/Talk-2B-GGUF/x..", "/mnt/models/Talk-2B-GGUF/../other"])
    {
        assert_eq!(told(alike), Vec::<String>::new(), "negative: {alike}");
    }
}

/// A folder said by the end of its path after a place nobody knows — the one above, a variable, a pattern — may be any folder of that end (#768), and all
/// that lies in each is the build's. The place alone says no name and holds nothing: one build would keep the whole library from the clean-up. A step up
/// out of a folder said by its name leaves the place known (#763).
#[test]
fn a_folder_said_by_its_end_after_an_unknown_place_may_be_any_of_that_end() {
    let (_folder, app) = library("texts-folder-ends");
    let told = |words: &str| {
        needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--models-dir {words} --top-k 40")}))
    };
    for place in ["..", "../..", "x/../..", "$SHELF/x/..", "$SHELF/..", "$SHELF", "${SHELF}", "$(cat shelf)", "/mnt/*"] {
        for end in ["", "/", "/*", "/$KIND"] {
            assert_eq!(told(&format!("{place}/maker/Q4_K_M{end}")), HALVES, "{place}…{end}");
            let every = told(&format!("{place}/default{end}"));
            assert_eq!(every, [OTHER, SPACED, SIGHT, FOLDER], "{place}…{end}: every folder of the name");
        }
        assert_eq!(
            told(&format!("{place}/Talk-2B-GGUF")),
            [HALVES[0], HALVES[1], SIGHT],
            "{place}: a folder of the library's root"
        );
        for none in ["", "/", "/*", "/Q4", "/maker/Q4_K_M/other", "/x-default", "/other/maker/Q4_K_M"] {
            assert_eq!(told(&format!("{place}{none}")), Vec::<String>::new(), "negative: {place}{none}");
        }
    }
    for none in
        ["maker/Q4_K_M", "./maker/Q4_K_M", "/mnt/models/x/maker/Q4_K_M", "/mnt/models/x/../maker/Q4_K_M", "x/../maker/Q4_K_M"]
    {
        assert_eq!(told(none), Vec::<String>::new(), "negative: {none}");
    }
    for one in ["$SHELF/default/see me.gguf", "($SHELF/default/see me.gguf)", "{\"x\": \"../default/see me.gguf\"}"] {
        assert_eq!(told(one), [SPACED], "one file of the folder, and the mark after it is no pattern: {one}");
    }
    assert_eq!(told("($SHELF/maker/default/mmproj-F16.gguf)"), [OTHER, SIGHT]);
    assert_eq!(told("$SHELF/default/mmproj-*.gguf"), [OTHER, SPACED, SIGHT, FOLDER], "a pattern may be any file there");
    let halves = HALVES.map(str::to_string);
    topology(&app, &[("box", 1, json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--models-dir ../maker/Q4_K_M"}))], json!({}));
    let left = |from: &str, to: &str, files: &[String]| cells(ModelGc::of(&app).left_behind(from, to, files));
    assert_eq!(left("Talk-2B-GGUF/maker", "Talk-2B-GGUF/other", &halves), ["box:c1"], "a rename does not write into its words");
    assert_eq!(left("Talk-2B/maker", "Talk-2B/other", &[]), Vec::<String>::new(), "negative");
    topology(&app, &[("box", 1, json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--models-dir ../maker"}))], json!({}));
    let left = |from: &str, to: &str| cells(ModelGc::of(&app).left_behind(from, to, &[]));
    assert_eq!(
        left("Talk-2B-GGUF/maker/Q4_K_M", "Talk-2B-GGUF/maker/Q5"),
        ["box:c1"],
        "the folder it lies in is said by its end"
    );
    assert_eq!(left("Talk-2B-GGUF/other/Q4_K_M", "Talk-2B-GGUF/other/Q5"), Vec::<String>::new(), "negative");
}

/// The path behind such a place may have a step up in it as well (#763), and the folder it leads to is said by its end all the same. A step in another word is
/// none of that path's: it does not make a build need the folder above the one it says.
#[test]
fn a_step_up_in_a_path_behind_an_unknown_place_is_taken() {
    let (_folder, app) = library("texts-steps-behind");
    let told = |words: &str| {
        needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--models-dir {words} --top-k 40")}))
    };
    let makers = told("../maker");
    assert_eq!(makers, [OTHER, SPACED, HALVES[0], HALVES[1], SIGHT, FOLDER]);
    let far = "../".repeat(200);
    for place in ["../", &far, "./../", "~/../", "x/../../", "$SHELF/", "$SHELF/../", "$SHELF/x/../", "${SHELF}", "/mnt/*/"] {
        for path in [
            "maker/other/../Q4_K_M",
            "other/../maker/Q4_K_M",
            "maker/two words/../Q4_K_M",
            "two words/../maker/Q4_K_M",
            "maker/Q4_K_M/x/y/../..",
            "maker/Q4_K_M/other/../",
            "maker/Q4_K_M/other/../*",
            "x/../../maker/Q4_K_M",
            // Each of these letters ends a path in a text, or is of a folder's name.
            "maker/a,b/../Q4_K_M",
            "maker/a=b/../Q4_K_M",
            "maker/a:b;c&d|e/../Q4_K_M",
            "maker/-old/../Q4_K_M",
            "maker/Q4 -v2/../Q4_K_M",
            "maker/a  b/../Q4_K_M",
            "a,b/../maker/Q4_K_M",
            "maker/a,b/c=d/../../Q4_K_M",
            "maker/x/../a,b/../Q4_K_M",
        ] {
            assert_eq!(told(&format!("{place}{path}")), HALVES, "{place}{path}");
        }
        let defaults = format!("{place}maker/default/x/..");
        assert_eq!(told(&defaults), [OTHER, SPACED, SIGHT, FOLDER], "{defaults}: a model that is such a folder too");
        for above in [
            "maker/Q4_K_M/..",
            "maker/Q4_K_M/../",
            "maker/x/y/../..",
            "maker/a,b/..",
            "maker/-old/../a=b/..",
            "maker/Q4_K_M/$T/../..",
        ] {
            assert_eq!(told(&format!("{place}{above}")), makers, "{place}{above}: the folder of every maker of the name");
        }
        for none in ["maker/Q4_K_M/../other", "maker/Q4_K_M/../../Q4_K", "other/../Q5", "maker/.."] {
            assert_eq!(told(&format!("{place}{none}")), Vec::<String>::new(), "negative: {place}{none}");
        }
    }
    for apart in [
        "$SHELF/maker/Q4_K_M --log x/../y",
        "$SHELF/maker/Q4_K_M --log x/..",
        "$SHELF/maker/Q4_K_M; cd x/..",
        "$SHELF/maker/Q4_K_M && ../../serve ../..",
        "../maker/Q4_K_M,../..",
        "$SHELF/maker/x/../Q4_K_M --log x/../y",
        "$SHELF/maker/x/../Q4_K_M; cd x/..",
        "$SHELF/maker/x/../Q4_K_M log/../out",
        "$SHELF/maker/x/../Q4_K_M log/x/../../out",
        "$SHELF/maker/x/../Q4_K_M ./../out",
        "$SHELF/maker/Q4_K_M/x/.. log/../out",
        "../maker/x/../Q4_K_M ../../out",
    ] {
        assert_eq!(told(apart), HALVES, "negative: the step is another path's: {apart}");
    }
}

/// A build says its files in more than one text, its own words, its variables and the folder it works in, and any of them may leave a folder open (#768).
#[test]
fn a_folder_left_open_in_any_text_of_the_build_is_asked() {
    let (_folder, app) = library("texts-each");
    let open = "$SHELF/maker/Q4_K_M";
    for (words, env, works_in) in [
        (open, "A=1", "/home/user"),
        ("--log /tmp/x", &format!("B=/tmp/y\nA={open}")[..], "/home/user"),
        ("--log /tmp/x", "B=/tmp/y", open),
        ("--log $LOG/x --models-dir $SHELF/maker/x/../Q4_K_M", "B=/tmp/y", ""),
    ] {
        let config = json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": "serve", "EXTRA_ARGS": words, "ENV": env, "WORKDIR": works_in});
        assert_eq!(needed_by(&app, config.clone()), HALVES, "{config}");
    }
    let beside = json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--log $LOG other/Q4_K_M"});
    assert_eq!(
        needed_by(&app, beside),
        Vec::<String>::new(),
        "negative: a variable is the word before, and no folder of the path"
    );
}

/// A build may go to work in a folder nobody says, by a `cd` or by its folder's own field, and name a model from there (#768). A path of two names was taken
/// for a repository's, and the folder was nobody's. From a folder said by its name the build has that one, with all in it.
#[test]
fn a_folder_said_from_a_working_folder_nobody_says_may_be_any_of_that_end() {
    let (_folder, app) = library("texts-works-in");
    let of = |command: &str, works_in: &str| {
        let config = json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": command, "WORKDIR": works_in});
        needed_by(&app, config)
    };
    for (command, works_in) in [
        ("cd $SHELF && serve --dir maker/Q4_K_M", ""),
        ("bash -c \"cd $SHELF; serve --dir ./maker/Q4_K_M/\"", ""),
        ("cd ${SHELF}/ && serve --dir=maker/Q4_K_M --port 1", ""),
        ("cd .. && serve --dir maker/x/../Q4_K_M", ""),
        ("serve --dir maker/Q4_K_M", "$SHELF"),
        ("serve --dir ./maker/Q4_K_M", "$SHELF/"),
        ("serve maker/Q4_K_M/", "$SHELF/*"),
        ("cd maker/Q4_K_M && serve .", "$SHELF"),
        ("cd $SHELF && cd maker/Q4_K_M && serve", ""),
        // A folder of one name is said as any value is.
        ("cd $SHELF && serve --dir Q4_K_M", ""),
        ("cd $SHELF; serve --dir=Q4_K_M; true", ""),
        ("serve Q4_K_M", "$SHELF"),
        ("cd Q4_K_M && serve .", "$SHELF"),
        // Any word of a shell for it, and any space behind that (#793).
        ("cd\t$SHELF; serve Q4_K_M", ""),
        ("pushd \"$SHELF\" && serve Q4_K_M", ""),
        ("chdir $SHELF; serve Q4_K_M", ""),
        ("cd $SHELF/.; serve Q4_K_M", ""),
        ("cd \"$SHELF\"/./ && serve maker/Q4_K_M", ""),
        ("cd ../.; serve Q4_K_M", ""),
        ("serve Q4_K_M", "$SHELF/."),
    ] {
        assert_eq!(of(command, works_in), HALVES, "{command}, in {works_in:?}");
    }
    assert_eq!(of("cd $SHELF && serve --mmproj maker/default/mmproj-F16.gguf", ""), [OTHER, SIGHT], "a file, as before");
    assert_eq!(of("cd $SHELF && serve Talk-2B-GGUF", ""), [HALVES[0], HALVES[1], SIGHT], "a model at the library's top");
    assert_eq!(of("cd $SHELF && serve 'Small Talk'", ""), [SPACED], "a name with a space in it");
    let stepping = "cd $SHELF && serve 'Small Talk/maker/x/../default'";
    assert_eq!(of(stepping, ""), [SPACED, FOLDER], "a model that is a folder is told by its name behind any step up");
    let known = json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--models-dir Q4_K_M", "WORKDIR": "$SHELF"});
    assert_eq!(needed_by(&app, known), HALVES, "said in another text than the folder it lies in");
    for (command, works_in) in [
        ("serve --dir maker/Q4_K_M", ""),
        ("serve --dir maker/Q4_K_M", "/home/user"),
        ("cd /home/user && serve --dir maker/Q4_K_M", ""),
        ("cd ~ && serve --dir maker/Q4_K_M", ""),
        ("cd $SHELF && serve --dir other/Q4_K_M", ""),
        ("cd $SHELF && serve --port 1", ""),
        ("cd $SHELF && serve /home/user/maker/Q4_K_M", ""),
        ("serve --dir Q4_K_M", ""),
        ("serve --dir Q4_K_M", "/home/user"),
        ("cd $SHELF && serve --dir Q4_K", ""),
        ("cd $SHELF && serve --Q4_K_M", ""),
        ("cd $SHELF && serve /home/user/Q4_K_M", ""),
    ] {
        assert_eq!(of(command, works_in), Vec::<String>::new(), "negative: {command}, in {works_in:?}");
    }
    let own = "/mnt/models/Talk-2B-GGUF/maker/Q4_K_M";
    assert_eq!(of("serve --dir maker/Q5", own), HALVES, "a folder said by its name is that one");
}

/// The folder a build goes to work in may be the library's own, or one above it, by whatever name its machine reads it (#768): a word of such a build may be a
/// folder at the library's top, and nobody here tells it from a name. A build that goes nowhere says a name by one word, and a repository by two.
#[test]
fn a_word_of_a_build_that_goes_to_work_in_a_folder_may_be_one_at_the_library_s_top() {
    let (_folder, app) = library("texts-at-the-top");
    put(&app, "Loom/config.json", br#"{"architectures": ["LoomForCausalLM"]}"#);
    put(&app, "Loom/model.safetensors", b"weights");
    let of = |command: &str, works_in: &str| {
        let config = json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": command, "WORKDIR": works_in});
        needed_by(&app, config)
    };
    for (command, works_in) in [
        ("cd /mnt/models && serve Talk-2B-GGUF", ""),
        ("bash -c 'cd /mnt/models; serve --dir=Talk-2B-GGUF/'", ""),
        ("serve --dir Talk-2B-GGUF/* --port 1", "/mnt/models"),
        ("serve --dir ./Talk-2B-GGUF", "~/models"),
        ("cd Talk-2B-GGUF && serve .", "/mnt/models"),
        ("serve --dir models/Talk-2B-GGUF", "/mnt"),
        ("cd\t/mnt/models; serve Talk-2B-GGUF", ""),
        ("pushd /mnt/models && serve Talk-2B-GGUF", ""),
        ("cd /mnt/models/.; serve Talk-2B-GGUF", ""),
        ("cd /mnt/models/Talk-2B-GGUF/.; serve x", ""),
    ] {
        assert_eq!(of(command, works_in), [HALVES[0], HALVES[1], SIGHT], "{command}, in {works_in:?}");
    }
    assert_eq!(of("serve 'Small Talk'", "/mnt/models"), [SPACED]);
    assert_eq!(of("serve Loom", "/mnt/models"), ["Loom"], "a model that is such a folder");
    let known = json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--models-dir Loom", "WORKDIR": "/mnt/models"});
    assert_eq!(needed_by(&app, known), ["Loom"], "said in another text than the folder it lies in");
    for (command, works_in) in [
        ("serve Talk-2B-GGUF", ""),
        ("serve --dir models/Talk-2B-GGUF", ""),
        ("serve --alias Loom", ""),
        ("abcd /mnt/models; serve Talk-2B-GGUF", ""),
        ("cdx /mnt/models; serve Talk-2B-GGUF", ""),
        ("popd; serve Talk-2B-GGUF", ""),
        ("serve --Talk-2B-GGUF", "/mnt/models"),
        ("serve Talk-2B-GGUF-old", "/mnt/models"),
        ("serve Big-Talk-2B-GGUF", "/mnt/models"),
        ("serve Talk-2B-GGUF/other", "/mnt/models"),
        ("serve --dir maker", "/mnt/models"),
        ("serve --port 1", "/mnt/models"),
    ] {
        assert_eq!(of(command, works_in), Vec::<String>::new(), "negative: {command}, in {works_in:?}");
    }
    of("serve Talk-2B-GGUF", "/mnt/models");
    let left = |from: &str, to: &str| cells(ModelGc::of(&app).left_behind(from, to, &[]));
    assert_eq!(left("Talk-2B-GGUF", "Talk-3B-GGUF"), ["box:c1"], "a rename does not write into its words");
    assert_eq!(left("Loom", "Loom-2"), Vec::<String>::new(), "negative");
}

/// A step up from a folder that is a link leads to the folder above the place the link leads to, as a system opens a path; a shell's `cd` goes back by the
/// words (#768). Nobody here knows which of the two a start is, so the folder by either reading is the build's.
#[test]
fn a_step_up_from_a_link_of_the_library_is_taken_by_where_it_leads_too() {
    let (_folder, app) = library("texts-steps-links");
    let models = app.models_dir();
    for (at, to) in [
        ("hazel/x", "../Talk-2B-GGUF/maker/default"),
        ("elm", "hazel/x"),
        ("oak/out", "/home/user/other"),
        ("oak/away", "/home/user/Talk-2B-GGUF/maker/x"),
        ("oak/ring", "ring"),
        ("oak/round", "../fir/round"),
        ("fir/round", "../oak/round"),
        ("Q8", "Talk-2B-GGUF"),
        ("hazel/top", "../oak"),
        // Its name alone ends the path of another one.
        ("top", "oak/deep"),
    ] {
        std::fs::create_dir_all(models.join(at).parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(to, models.join(at)).unwrap();
    }
    put(&app, "Q5/moss.gguf", b"weights");
    put(&app, "hazel/Q4_K_M/near.gguf", b"weights");
    put(&app, "oak/Q4_K_M/oak.gguf", b"weights");
    put(&app, "fir/Q4_K_M/fir.gguf", b"weights");
    let near = "hazel/Q4_K_M/near.gguf";
    let told = |words: &str| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--dir {words} --x 1")}));
    let both = [HALVES[0], HALVES[1], near];
    // By the words this is a folder of the name right behind the place: where nobody says the place, any of them.
    let every = [HALVES[0], HALVES[1], "fir/Q4_K_M/fir.gguf", near, "oak/Q4_K_M/oak.gguf"];
    for (root, by_a_link) in
        [("/mnt/models/", &HALVES[..]), ("", &HALVES), ("/mnt/models/fir/../", &HALVES), ("$SHELF/", &every), ("../", &every)]
    {
        assert_eq!(told(&format!("{root}hazel/x/../Q4_K_M")), both, "{root}: by the link, and by the words");
        assert_eq!(told(&format!("{root}elm/../Q4_K_M")), by_a_link, "{root}: a link to a link");
        assert_eq!(told(&format!("{root}hazel/x/more/../../Q4_K_M")), both, "{root}: a step back to the link first");
        assert_eq!(told(&format!("{root}Q8/../Talk-2B-GGUF/maker/Q4_K_M")), HALVES, "{root}: a link at the library's top");
    }
    assert_eq!(
        told("/mnt/models/hazel/x/../../Q4_K_M"),
        Vec::<String>::new(),
        "negative: two steps lead to the model's own folder"
    );
    assert_eq!(told("/mnt/models/hazel/x/../Q8_0"), Vec::<String>::new(), "negative: no such folder there");
    for root in ["/mnt/models/", "~/models/", ""] {
        assert_eq!(told(&format!("{root}hazel/top/../Q5")), ["Q5/moss.gguf"], "{root}: above a folder at the top is the library");
    }
    for none in ["oak/out", "oak/away", "oak/ring", "oak/round"] {
        let by_words = "oak/Q4_K_M/oak.gguf";
        assert_eq!(told(&format!("/mnt/models/{none}/../Q4_K_M")), [by_words], "{none}: it leads to no place of the library");
    }
    assert_eq!(
        told("/mnt/models/big-hazel/x/../Q4_K_M"),
        Vec::<String>::new(),
        "negative: a folder whose name only ends the same"
    );
}

/// A link may lead to a folder with another one in it, and a text goes through the first to the second: a step up from there leads above the place the second
/// leads to, by whatever links it is said. One that goes through a link to the library's root, `fir/far`, leads to such a folder too.
#[test]
fn a_step_up_from_a_link_behind_another_one_is_taken_by_where_it_leads_too() {
    let (_folder, app) = library("texts-steps-links-behind");
    let models = app.models_dir();
    for (at, to) in [
        ("oak/in", "../Talk-2B-GGUF/maker/default"),
        ("oak/out", "/home/user/other"),
        ("oak/all", ".."),
        ("hazel/top", "../oak"),
        ("fir/more", "../hazel/top"),
        ("ash/in", "../Talk-2B-GGUF/maker/default"),
        ("fir/far", "../oak/all/ash"),
    ] {
        std::fs::create_dir_all(models.join(at).parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(to, models.join(at)).unwrap();
    }
    let by_words = "oak/Q4_K_M/oak.gguf";
    put(&app, by_words, b"weights");
    let told =
        |words: &str| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--dir {words}/../Q4_K_M --x 1")}));
    for root in ["/mnt/models/", "", "$SHELF/", "../"] {
        for link in ["oak/in", "hazel/top/in", "fir/more/in", "oak/all/oak/in"] {
            assert_eq!(
                told(&format!("{root}{link}")),
                [HALVES[0], HALVES[1], by_words],
                "{root}{link}: by the link, and by the words"
            );
        }
        for link in ["ash/in", "oak/all/ash/in", "fir/far/in"] {
            assert_eq!(told(&format!("{root}{link}")), HALVES, "{root}{link}: by the link; nothing lies there by the words");
        }
        for none in ["oak/out", "hazel/top/out"] {
            assert_eq!(told(&format!("{root}{none}")), [by_words], "negative: {root}{none}: it leads to no place of the library");
        }
    }
}

/// A path may say one name twice, `Q4/fir/Q4`, and a text may say any end of it. Where two of them stand at one place, `Q4` and `Q4 old/Q4`, either may be
/// meant: a space is of a name, or parts two words.
#[test]
fn a_path_that_says_a_name_twice_is_told_by_each_of_its_ends() {
    let (_folder, app) = library("texts-twice");
    let (at_the_top, deeper, above) = ("Q5/moss/Q5/moss.gguf", "birch/Q4/fir/Q4/fir.gguf", "birch/Q4/fir/fir.gguf");
    let (spaced, over) = ("birch/Q6 old/Q6/old.gguf", "birch/Q6 old/over.gguf");
    for rel in [at_the_top, deeper, above, spaced, over] {
        put(&app, rel, b"weights");
    }
    let told =
        |words: &str| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--models-dir {words} --x 1")}));
    for place in ["../", "$SHELF/", "${SHELF}/", "/mnt/*/"] {
        for end in ["", "/", "/*"] {
            for (path, needs) in [
                ("Q5/moss/Q5", &[at_the_top][..]),
                ("moss/Q5", &[at_the_top]),
                ("Q4/fir/Q4", &[deeper]),
                ("fir/Q4", &[deeper]),
                ("Q4/fir", &[deeper, above]),
                ("Q4", &[deeper, above]),
            ] {
                assert_eq!(told(&format!("{place}{path}{end}")), needs, "{place}{path}{end}");
            }
        }
        for (words, needs) in [
            ("Q6 old", &[spaced, over][..]),
            ("Q6 old/Q6", &[spaced]),
            ("Q6 old/Q6/other", &[spaced]),
            ("Q6 old/other", &[spaced]),
        ] {
            assert_eq!(told(&format!("{place}{words}")), needs, "{place}{words}: a name with a space, or two words");
        }
        for none in ["Q5/moss/Q5/other", "Q4/fir/Q4/other", "Q4/fir/other", "fir/Q7", "Q4/Q4", "Q4/fir/Q44", "Q6-old/Q6/other"] {
            assert_eq!(told(&format!("{place}{none}")), Vec::<String>::new(), "negative: {place}{none}");
        }
    }
}

/// Two models' folders of one name. A file of one name lies in both, and one of them has a folder of its own name in it.
const VOICES: [&str; 2] = ["Other-9B/maker/voice", "Talk-2B/maker/voice"];

/// The library with both of them.
fn voices(name: &str) -> (crate::tests::TestFolder, std::sync::Arc<App>) {
    let (folder, app) = library(name);
    for (voice, files) in [
        (VOICES[0], &["config.json", "weights.safetensors"][..]),
        (VOICES[1], &["config.json", "model.safetensors", "onnx/x.onnx", "more/voice/early.bin", "my words.bin"]),
    ] {
        for file in files {
            put(&app, &format!("{voice}/{file}"), b"{}");
        }
    }
    (folder, app)
}

/// A model that is a folder goes whole, so the build that says a file in it needs it all (#768). A path that says the file after a place nobody knows, or
/// with no folder before it, tells the folder by the end of its path: every folder of that end the file may lie in, and none it does not.
#[test]
fn a_file_said_in_a_model_s_folder_by_the_end_of_its_path_needs_the_folder() {
    let (_folder, app) = voices("texts-in-a-folder");
    std::os::unix::fs::symlink("../../far", app.models_dir().join(VOICES[1]).join("far")).unwrap();
    let told =
        |words: &str| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--draft {words} --top-k 40")}));
    for place in ["..", "../..", "x/../..", "$SHELF/x/..", "$SHELF/..", "$SHELF", "${SHELF}", "$(cat shelf)", "/mnt/*"] {
        for end in ["voice", "maker/voice"] {
            for file in [
                "model.safetensors",
                "model",
                "onnx/x.onnx",
                "onnx/x",
                "onnx",
                "onnx/",
                "onnx/*.onnx",
                "onnx/../model",
                "x/y/../../onnx",
                "more/$KIND",
                "my words.bin",
                "far/none.bin",
            ] {
                assert_eq!(told(&format!("{place}/{end}/{file}")), [VOICES[1]], "{place}/{end}/{file}");
            }
            for file in ["config.json", "*.json", "$FILE", "{a,b}.json"] {
                assert_eq!(told(&format!("{place}/{end}/{file}")), VOICES, "{place}/{end}/{file}");
            }
            for none in [
                "none.bin",
                "config.json.old",
                "y-config.json",
                "onnx/none.onnx",
                "old/config.json",
                "../x/config.json",
                "mod/x.bin",
            ] {
                assert_eq!(told(&format!("{place}/{end}/{none}")), Vec::<String>::new(), "negative: {place}/{end}/{none}");
            }
        }
        assert_eq!(
            told(&format!("{place}/voice/old/x.onnx")),
            [VOICES[1]],
            "{place}: no such path, and no other file of the name"
        );
        assert_eq!(told(&format!("{place}/voice/early.bin")), [VOICES[1]], "{place}: in a folder of that name in the folder");
        for none in
            ["config.json", "my-voice/config.json", "voice-2/config.json", "x-voice/model.safetensors", "other/voice/config.json"]
        {
            assert_eq!(told(&format!("{place}/{none}")), Vec::<String>::new(), "negative: {place}/{none}");
        }
    }
    for path in [
        "maker/voice/model.safetensors",
        "voice/model.safetensors",
        "voice/onnx/x.onnx",
        "maker/voice/onnx",
        "voice/my words.bin",
    ] {
        for before in ["", "./", "a,", "${SHELF}", "/mnt/models/x/../", "x/../"] {
            assert_eq!(told(&format!("{before}{path}")), [VOICES[1]], "{before}{path}: a folder a step up leaves may be a link");
        }
    }
    for path in ["maker/voice/config.json", "voice/config.json", "maker/voice"] {
        assert_eq!(told(path), VOICES, "{path}");
    }
    for file in ["model.safetensors", "none.bin"] {
        assert_eq!(told(&format!("/mnt/models/{}/{file}", VOICES[1])), [VOICES[1]], "said from a root it is that folder: {file}");
    }
    for none in [
        "voice",
        "voice/ model.safetensors",
        "voice/onnx -x a.bin",
        "voice/none.bin",
        "voice/Talk-2B",
        "/mnt/models/x/../voice/model",
        "/mnt/models/x/../voice/none.bin",
        "../Voice/model.safetensors",
        "$SHELF/voice/Model.safetensors",
        "model.safetensors",
        "/home/user/voice/model.safetensors",
        "-voice/model.safetensors",
    ] {
        assert_eq!(told(none), Vec::<String>::new(), "negative: {none}");
    }
}

/// Every door is told the same of such a folder: the list, the deletion, the rows of the libraries, the copies of a page and of a machine, a move and a
/// rename. A build may say the file by the line of its engine ID, in its own words, or in the command it is.
#[test]
fn every_door_keeps_the_folder_of_a_file_said_by_the_end_of_its_path() {
    let (_folder, app) = controller_at("texts-doors", 100_000);
    let speaker = "Talk-2B/maker/speaker";
    for (model, file) in [(speaker, "model.safetensors"), (VOICES[1], "model.safetensors"), (VOICES[0], "weights.safetensors")] {
        for file in [file, "config.json"] {
            put(&app, &format!("{model}/{file}"), b"{}");
        }
    }
    let line = "serve --model {model} --port {port} --voice {model}/../voice/model.safetensors";
    let row = json!({"number": "E1", "name": null, "engine": "seer", "version": {"kind": "none"}, "place": 1, "launch": {"command": line}});
    app.admin.saving(|doc| doc.insert("engineIds".to_string(), json!({"next": 2, "ids": [row]})));
    let command = format!("cd /mnt/models/{speaker} && serve --voice ../voice/model.safetensors --port $PORT");
    for config in [
        json!({"RUNNER": "seer", "MODEL_FILE": speaker}),
        json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--draft $SHELF/voice/model.safetensors"}),
        json!({"RUNNER": "llama-server", "EXTRA_ARGS": "--draft maker/voice/model.safetensors"}),
        json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": command}),
    ] {
        let machine = |running: bool| json!({"box": {"lastSeen": 100_000, "llamaNodes": [{"port": 1, "running": running}]}});
        topology(&app, &[("box", 1, config.clone())], machine(true));
        let gc = ModelGc::of(&app);
        let who = json!(["box:c1"]);
        let asked = |rows: &[Value]| rows.iter().map(|row| row["referencedBy"].clone()).collect::<Vec<_>>();
        let rows = || VOICES.map(|voice| json!({"path": voice, "kind": "safetensors"})).to_vec();
        let list = gc.list_unused();
        let listed =
            VOICES.map(|voice| list["files"].as_array().unwrap().iter().find(|row| row["path"] == voice).unwrap().clone());
        assert_eq!(asked(&listed), [json!([]), who.clone()], "the list: {config}");
        assert_eq!(listed[1]["readBy"], who, "{config}");
        assert_eq!(refused(&app, json!([VOICES[1]])).map(|said| said.0), Some(409), "the deletion: {config}");
        assert!(app.models_dir().join(VOICES[1]).join("model.safetensors").exists(), "{config}");
        let mut copies = rows();
        gc.name_copies(copies.iter_mut());
        assert_eq!(asked(&copies), [json!([]), who.clone()], "a page's copies: {config}");
        let lost = |rel: &str| gc.losing(&Owners::of(&gc.references()), rel).into_iter().collect::<Vec<_>>();
        assert_eq!((lost(VOICES[0]), lost(VOICES[1])), (vec![], vec!["box:c1".to_string()]), "a machine's copy: {config}");
        for (voice, holds) in [(VOICES[0], &[][..]), (VOICES[1], &["box:c1"])] {
            assert_eq!(gc.holders(&[voice.to_string()]), holds, "a move of {voice}: {config}");
            assert_eq!(gc.holders_in(voice), holds, "a rename of {voice}: {config}");
            assert_eq!(
                cells(gc.left_behind(voice, "Talk-2B/maker/x", &[])),
                holds,
                "its words after a rename of {voice}: {config}"
            );
        }
        let mut libraries = vec![json!({"id": "lib-a", "files": rows()})];
        libraries[0]["files"].as_array_mut().unwrap().push(json!({"path": "Fern-1B/maker/voice", "kind": "safetensors"}));
        gc.name_libraries(&mut libraries);
        let by = asked(libraries[0]["files"].as_array().unwrap());
        assert_eq!(by[..2], [json!([]), who.clone()], "a library's rows: {config}");
        assert_eq!(by[2], who, "what lies in a folder of a library alone is not known: {config}");
        topology(&app, &[("box", 1, config.clone())], machine(false));
        assert_eq!(refused(&app, json!([VOICES[1]])).map(|said| said.0), Some(409), "it is stopped: {config}");
        assert_eq!(gc.holders_in(VOICES[1]), Vec::<String>::new(), "nobody reads it now: {config}");
    }
}

/// No engine's version is asked so: the removal of one asks who names its folder (`BuildTexts::name`), and a program said by the end of its folder's path
/// is nobody's folder there, as before.
#[test]
fn a_program_said_by_the_end_of_its_folder_s_path_names_no_version() {
    let (_folder, app) = voices("texts-version");
    let names = |words: &str| {
        let texts = BuildTexts::of([words], app.runners.weight_formats(), None).unwrap();
        [texts.name("engines/llama-server/b9999"), texts.name(VOICES[1])]
    };
    for place in ["..", "$BIN", "${BIN}", "llama-server", "$BIN/llama-server", "."] {
        assert_eq!(names(&format!("{place}/b9999/llama-server --port $PORT")), [false, false], "{place}");
    }
    assert_eq!(names("~/engines/llama-server/b9999/llama-server --port $PORT"), [true, false]);
    assert_eq!(names("$BIN/llama-server/b9999 --port $PORT"), [true, false], "said to its end");
    assert_eq!(names("$SHELF/voice/model.safetensors"), [false, false], "a model's folder is asked by another door");
}

/// Every step up taken is one more copy of the text, and a saved text is read at every look at the library: one of nothing but steps is not to fill the
/// memory. So a text of more steps than that is not read, and what it names is not known: its build needs every file (#763).
#[test]
fn a_text_of_more_steps_up_than_are_taken_names_every_file() {
    let (_folder, app) = library("texts-steps");
    let deep =
        |steps: usize| format!("--models-dir /mnt/models/Talk-2B-GGUF{}{}/maker/Q4_K_M", "/x".repeat(steps), "/..".repeat(steps));
    let reads = |words: &str| needed_by(&app, json!({"RUNNER": "llama-server", "EXTRA_ARGS": words}));
    assert_eq!(reads(&deep(256)), HALVES, "read to its end");
    let mut every = vec![SIGHT, OTHER, SPACED, HALVES[0], HALVES[1], FOLDER];
    every.sort_unstable();
    assert_eq!(reads(&deep(257)), every);
    // Behind a folder nobody says each path may read on through every one after it: fifty of short names are read, and of long ones they fill the memory.
    let many = |name: &str| format!("cd $SHELF; serve{}", format!(" {name}/x/../b").repeat(50));
    assert_eq!(
        (reads(&many("a")), reads(&many(&"a".repeat(250)))),
        (Vec::new(), every.iter().map(|rel| rel.to_string()).collect())
    );
    // Pages of words are no name of a folder: no path goes on through them, and none of them fills the memory.
    let pages = "so it goes ".repeat(1000);
    assert_eq!(reads(&format!("cd $SHELF; serve --say '{pages}' --log x/../y --dir maker/x/../Q4_K_M")), HALVES);
    let words = deep(5000);
    let texts = BuildTexts::of(["--top-k 40 --log /a", words.as_str()], app.runners.weight_formats(), None).unwrap();
    assert!(texts.said.len() < words.len() * 2, "{} bytes are kept of a text of {}", texts.said.len(), words.len());
    assert!(
        texts.name(OTHER) && texts.name("engines/llama-server/b9999"),
        "a rename and the removal of an engine ask the same texts"
    );
}

/// A build that is a command names its files in the command, in its variables, and by the folder it works in.
#[test]
fn a_command_its_variables_and_its_folder_name_files_too() {
    let (_folder, app) = library("texts-command");
    let command = |fields: Value| {
        let mut config = json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": "bash ~/serve.sh $PORT"});
        config.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        needed_by(&app, config)
    };
    assert_eq!(command(json!({"COMMAND": format!("./serve --port $PORT -m /mnt/models/{SIGHT}")})), [SIGHT]);
    assert_eq!(command(json!({"COMMAND": format!("bash -c \"./serve -m '/mnt/models/{SPACED}'; true\"")})), [SPACED]);
    assert_eq!(command(json!({"COMMAND": format!("cd /mnt/models/{FOLDER}; python3 -m serve .")})), [FOLDER]);
    assert_eq!(command(json!({"COMMAND": format!("(serve /mnt/models/{SIGHT})|tee log")})), [SIGHT]);
    assert_eq!(command(json!({"ENV": format!("A=1\nLLAMA_ARG_MMPROJ=/mnt/models/{SPACED}")})), [SPACED], "a value is one word");
    assert_eq!(command(json!({"WORKDIR": format!("/mnt/models/{FOLDER}")})), [FOLDER]);
    assert_eq!(command(json!({})), Vec::<String>::new(), "negative: a script of the home folder names no model");
}

/// The value of an alias is a path as it is typed: the one of a kind «File», and any other. A value with a place keeps its word beside it.
#[test]
fn the_value_of_an_alias_names_its_file() {
    let (_folder, app) = library("texts-values");
    for (value, want) in [
        (json!(SIGHT), &[SIGHT][..]),
        (json!(format!("/mnt/models/{SPACED}")), &[SPACED]),
        (json!({"place": "card", "card": 0, "value": SIGHT}), &[SIGHT]),
        (json!({"place": "ram", "value": HALVES[0]}), &HALVES),
        (json!("Talk-2B-GGUF"), &[]),
        (json!(true), &[]),
        (json!({"place": "ram"}), &[]),
    ] {
        topology(&app, &[("box", 1, json!({"RUNNER": "llama-server"}))], json!({}));
        app.admin.saving(|doc| doc["topology"]["serverSlots"]["c1"]["values"] = json!({"A1": value}));
        assert_eq!(needed(&app), want, "{value}");
    }
}

/// A field that says the path from the root of its machine, or from a home folder there, names the file as well: the page writes the path
/// from the library's root, an agent or a person may write the other, and the scout takes it.
#[test]
fn a_field_that_says_the_machine_s_own_root_names_its_file() {
    let (_folder, app) = library("texts-fields");
    let sight = format!("/mnt/models/{SIGHT}");
    assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "MMPROJ_FILE": sight})), [SIGHT]);
    assert_eq!(needed_by(&app, json!({"RUNNER": "llama-server", "MMPROJ_FILE": format!("~/models/{SIGHT}")})), [SIGHT]);
    assert_eq!(needed_by(&app, json!({"RUNNER": "vllm", "VLLM_MODEL": format!("/mnt/models/{FOLDER}")})), [FOLDER]);
    for (none, why) in [
        (json!({"RUNNER": "transcribe", "MODEL_FILE": "", "MMPROJ_FILE": sight}), "a field its engine never reads"),
        (json!({"RUNNER": "vllm", "VLLM_MODEL": "maker/Talk-2B"}), "the name of a repository"),
        (
            json!({"RUNNER": "llama-server", "MMPROJ_FILE": "mmproj-F16.gguf"}),
            "a field says the path from the library's root: no other",
        ),
    ] {
        assert_eq!(needed_by(&app, none), Vec::<String>::new(), "negative: {why}");
    }
}

/// The words of an alias's command, and the line of an engine ID, are the start's as much as the build's own: a build that gives the alias a
/// value, and one kept on the engine ID, need the files they name. An alias and an engine ID no build uses hold nothing.
#[test]
fn the_words_of_an_alias_and_the_line_of_an_engine_id_name_files_too() {
    let (_folder, app) = library("texts-lines");
    let sight = format!("/mnt/models/{SIGHT}");
    let line = format!("{{home}}/serve --port {{port}} --model {{model}} --sight /mnt/models/{OTHER}");
    app.admin.saving(|doc| {
        doc.insert("paramEntries".to_string(), json!({"A1": {"commands": {"E1": {"words": ["--mmproj", sight]}}}}));
        let row = json!({"number": "E1", "name": null, "engine": "seer", "version": {"kind": "none"}, "place": 1, "launch": {"command": line}});
        doc.insert("engineIds".to_string(), json!({"next": 2, "ids": [row]}));
    });
    let build = |fields: Value| {
        topology(&app, &[("box", 1, json!({"RUNNER": "llama-server"}))], json!({}));
        app.admin.saving(|doc| {
            let slot = doc["topology"]["serverSlots"]["c1"].as_object_mut().unwrap();
            slot.extend(fields.as_object().unwrap().clone());
        });
        needed(&app)
    };
    assert_eq!(build(json!({})), Vec::<String>::new(), "negative: no build uses either");
    assert_eq!(build(json!({"values": {"A1": true}})), [SIGHT]);
    assert_eq!(build(json!({"engineId": "E1"})), [OTHER]);
}

/// The controller's own launch config has words of its own too, and is no build to delete with the file.
#[test]
fn the_own_words_of_the_controllers_own_config_name_their_file() {
    let (_folder, app) = library("texts-legacy");
    std::fs::create_dir_all(app.paths.start_script.parent().unwrap()).unwrap();
    let block = format!("# BEGIN LLAMA CONFIG\nEXTRA_ARGS=\"--mmproj /mnt/models/{SIGHT}\"\n# END LLAMA CONFIG\n");
    std::fs::write(&app.paths.start_script, block).unwrap();
    assert_eq!(needed(&app), [SIGHT]);
    assert_eq!(Owners::of(&ModelGc::of(&app).references()).of_file(SIGHT), ["legacy"]);
}

/// A move and a rename wait for no running build, whichever way it names its file: one that names it in its own words reads it as well.
#[test]
fn a_running_build_holds_the_file_of_its_own_words() {
    let (_folder, app) = controller_at("texts-running", 100_000);
    for rel in [SIGHT, OTHER] {
        put(&app, rel, b"weights");
    }
    let words = |rel: &str| json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--mmproj /mnt/models/{rel}")});
    let reports = json!([{"port": 1, "running": true}, {"port": 2, "running": false}]);
    topology(
        &app,
        &[("box", 1, words(SIGHT)), ("box", 2, words(OTHER))],
        json!({"box": {"lastSeen": 100_000, "llamaNodes": reports}}),
    );
    let gc = ModelGc::of(&app);
    assert_eq!(gc.holders(&[SIGHT.to_string(), OTHER.to_string()]), ["box:c1"], "the other one does not run");
    let list = gc.list_unused();
    let said: Vec<_> =
        list["files"].as_array().unwrap().iter().map(|row| (&row["path"], &row["referencedBy"], &row["readBy"])).collect();
    let (one, two, none) = (json!(["box:c1"]), json!(["box:c2"]), json!([]));
    assert_eq!(said, [(&json!(OTHER), &two, &none), (&json!(SIGHT), &one, &one)], "the list says who reads each");
    assert_eq!(gc.holders_in(SIGHT), ["box:c1"]);
    assert_eq!(gc.holders_in("Talk-2B-GGUF/maker/default"), ["box:c1"], "the folder it lies in");
    assert_eq!(gc.holders_in("Talk-2B-GGUF/maker/Q4_K_M"), Vec::<String>::new(), "negative: the folder beside it");
    assert_eq!(gc.holders_in("Other-9B-GGUF/maker/default"), Vec::<String>::new(), "negative: of the build that does not run");
}

/// The file goes with the build that names it in its own words, as with one that names it in a field: the deletion names the build, stops
/// without a word for it, and once the build is gone the file is offered again. The build of a machine that does not answer counts too.
#[test]
fn a_file_of_the_own_words_goes_with_its_build() {
    let (_folder, app) = library("texts-delete");
    let id = CellId::of_port(1);
    let words = json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--mmproj /mnt/models/{SIGHT}")});
    topology(&app, &[("box", 1, words)], json!({"box": {"lastSeen": 1}}));
    assert_eq!(refused(&app, json!([SIGHT])).map(|said| said.0), Some(409));
    let found = ModelGc::of(&app).references();
    assert_eq!(Owners::of(&found).of_file(SIGHT), [format!("box:{id}")]);
    assert_eq!(Owners::of(&found).of_file(OTHER), Vec::<String>::new());
    let mut libraries = vec![json!({"id": "lib-a", "files": [{"path": SIGHT}, {"path": OTHER}]})];
    ModelGc::of(&app).name_libraries(&mut libraries);
    let said: Vec<&Value> = libraries[0]["files"].as_array().unwrap().iter().map(|row| &row["referencedBy"]).collect();
    assert_eq!(said, [&json!([format!("box:{id}")]), &json!([])], "a library's file says who needs it, as this disk's does");
    app.admin.saving(|doc| Topology::of(doc).slots().clear());
    assert_eq!(needed(&app), Vec::<String>::new(), "the build is gone: nobody needs it");
    topology(
        &app,
        &[("box", 1, json!({"RUNNER": "llama-server", "EXTRA_ARGS": format!("--mmproj /mnt/models/{SIGHT}")}))],
        json!({}),
    );
    let said = ModelGc::of(&app).delete(&json!({"files": [SIGHT], "withCells": true})).unwrap();
    assert_eq!((&said["deleted"], &said["cells"]), (&json!([SIGHT]), &json!([{"cellId": id, "hostId": "box"}])));
    assert!(!app.models_dir().join(SIGHT).exists());
}
