//! A model a build says by a variable it sets itself or by a part of the name (#793). The other rules know a name by all its letters, so such a model was nobody's,
//! and the clean-up offered it.

use super::super::tests::{FOLDER, HALVES, OTHER, SIGHT, SPACED, library, needed_by};
use super::*;
use crate::app::App;
use crate::models::gc::ModelGc;
use crate::models::gc::tests::{cells, put};
use serde_json::json;

/// What one build needs that starts by `command` with the variables `env`.
fn needed(app: &App, command: &str, env: &str) -> Vec<String> {
    needed_by(app, json!({"RUNNER": "custom", "CELL_KIND": "command", "COMMAND": command, "ENV": env}))
}

/// A variable is what the build sets it to, wherever it does: in its field for them, in the command itself, or where the variable is used. One that nobody here
/// sets stays a folder nobody says, and holds nothing by itself.
#[test]
fn a_model_said_by_a_variable_the_build_sets_is_needed() {
    let (_folder, app) = library("filled-values");
    for (command, env) in [
        ("serve /mnt/models/$NAME --port 1", "NAME=Other-9B-GGUF"),
        ("serve /mnt/models/${NAME}/", "A=1\nNAME=\"Other-9B-GGUF\"\nB=2"),
        ("serve /mnt/models/${NAME%/}", "NAME=Other-9B-GGUF/"),
        ("NAME=Other-9B-GGUF; serve \"/mnt/models/$NAME\"", ""),
        ("bash -c 'export NAME=Other-9B-GGUF && serve /mnt/models/$NAME'", ""),
        ("serve /mnt/models/${NAME:-Other-9B-GGUF}", ""),
        ("NAME=${NAME:-${BASE:-Other-9B-GGUF}}; serve /mnt/models/$NAME", ""),
        ("serve /mnt/models/$NAME", "NAME=$BASE-GGUF\nBASE=Other-9B"),
        ("BASE=Other-9B; NAME=${BASE}-GGUF; serve /mnt/models/$NAME", ""),
        ("serve /mnt/models/$NAME", "NAME=${BASE:-Other-9B}-${KIND}\nKIND=GGUF"),
        ("serve /mnt/models/Other-$SIZE-GGUF", "SIZE=9B"),
        ("serve $SHELF/$NAME", "NAME=Other-9B-GGUF"),
        ("serve /mnt/models/$NAME", "PATH=/x:$PATH\nNAME=Other-9B-GGUF"),
    ] {
        assert_eq!(needed(&app, command, env), [OTHER], "{command}, with {env:?}");
    }
    assert_eq!(needed(&app, "serve $SHELF/$KIND", "KIND=Q4_K_M"), HALVES, "every folder of that end");
    assert_eq!(needed(&app, "serve /mnt/models/$NAME", "NAME=Small Talk"), [SPACED], "a name with a space in it");
    for (command, env) in [
        ("serve /mnt/models/$NAME", ""),
        ("serve /mnt/models/$NAMES", "NAME=Other-9B-GGUF"),
        ("serve /mnt/models/$NAME", "NAME=Other\nBASE=Other-9B-GGUF"),
        ("serve --name $NAME", "NAME=Other-9B-GGUF"),
        ("serve --log /tmp/$NAME", "NAME=default"),
        ("serve $BIN/x --path $PATH", "PATH=/x:$PATH\nBIN=/y"),
    ] {
        assert_eq!(needed(&app, command, env), Vec::<String>::new(), "negative: {command}, with {env:?}");
    }
    needed(&app, "serve /mnt/models/$NAME", "NAME=Other-9B-GGUF");
    let left = |from: &str, to: &str| cells(ModelGc::of(&app).left_behind(from, to, &[]));
    assert_eq!(left("Other-9B-GGUF", "Other-10B-GGUF"), ["box:c1"], "a rename does not write into its words");
    assert_eq!(left("Talk-2B-GGUF", "Talk-3B-GGUF"), Vec::<String>::new(), "negative");
}

/// A part of a name says every name of the library that fits it, where a path would say that name: a shell's pattern, or a value nobody here knows. What says no
/// letter of a name holds nothing, for one build would keep the whole library, but for a file at the library's own top.
#[test]
fn a_part_of_a_name_says_every_name_of_the_library_that_fits() {
    let (_folder, app) = library("filled-parts");
    put(&app, "loose.gguf", b"weights");
    let talks = [HALVES[0], HALVES[1], SIGHT, FOLDER];
    for (command, want) in [
        ("serve /mnt/models/Other*", &[OTHER][..]),
        ("serve '/mnt/models/'Other*/ --port 1", &[OTHER]),
        ("serve /mnt/models/*-9B-*", &[OTHER]),
        ("serve /mnt/models/Other-?B-GGUF", &[OTHER]),
        ("serve /mnt/models/Other-[79]B-GGUF", &[OTHER]),
        ("serve /mnt/models/[OX]ther-9B-GGUF", &[OTHER]),
        ("cd /mnt/models && serve [!T]ther-9B-GGUF/*", &[OTHER]),
        ("serve /mnt/models/*/[mX]aker/default/mmproj-F16.gguf", &[OTHER, SIGHT]),
        ("serve /mnt/models/{Other,Another}-9B-GGUF", &[OTHER]),
        ("serve /mnt/models/{Other-9B-GGUF,Another}/", &[OTHER]),
        ("cd /mnt/models && serve {Another,Other-9B-GGUF}/{maker,other}", &[OTHER]),
        ("serve $SHELF/{Another,{Other,Else}-{8,9}B-GGUF}", &[OTHER]),
        ("serve /mnt/models/{Another,Small Talk}", &[SPACED]),
        ("serve /mnt/models/Other-$SIZE-GGUF", &[OTHER]),
        ("serve /mnt/models/Other-$(cat size)", &[OTHER]),
        ("serve /mnt/models/$(cat maker)-9B-GGUF", &[OTHER]),
        ("serve $(ls -d /mnt/models/Other* | head -1)", &[OTHER]),
        ("serve $SHELF/Other*", &[OTHER]),
        ("cd $SHELF && serve Other*", &[OTHER]),
        ("cd /mnt/models && serve Other*", &[OTHER]),
        ("NAME=Other*; serve /mnt/models/$NAME", &[OTHER]),
        ("serve /mnt/models/Talk*", &talks),
        ("serve '/mnt/models/Small T'* --port 1", &[SPACED]),
        ("serve $SHELF/Q4*", &HALVES),
        ("cd \"$SHELF\" && serve Q4*", &HALVES),
        ("serve --mmproj mmproj*.gguf", &[OTHER, SIGHT]),
        ("serve /mnt/models/*.gguf", &["loose.gguf"]),
        ("cd /mnt/models && serve *.gguf", &["loose.gguf"]),
    ] {
        assert_eq!(needed(&app, command, ""), want, "{command}");
    }
    for command in [
        "serve /mnt/models/*",
        "serve $SHELF/*",
        "serve /mnt/models/*.bin",
        "serve /mnt/models/Walk*",
        "serve /mnt/models/other*",
        "serve /mnt/models/maker*",
        "serve --name Other*",
        "serve --name [OX]ther-9B-GGUF",
        "serve --name {Other-9B-GGUF,Another}",
        "serve --limit '{\"Other-9B-GGUF\": 1, \"image\": [1,2]}' --x {maker,default}",
        "serve -ot 'blk\\.(6|7)\\.ffn_.*_exps\\.=CPU'",
    ] {
        assert_eq!(needed(&app, command, ""), Vec::<String>::new(), "negative: {command}");
    }
}

/// The names of what a text sets are known by their letters alone, and a value is filled in wherever its variable stands. A pair that say each other have no end:
/// the build needs every file, as one with more text than is kept does.
#[test]
fn a_value_is_filled_in_until_nothing_more_is_known() {
    let filled = |texts: &[&str]| {
        let texts: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
        let filled = BuildTexts::filled(&texts, false, None)?;
        Some(filled.into_iter().filter(|text| !texts.contains(text)).collect::<Vec<_>>())
    };
    for (texts, want) in [
        (&["/m/$A /n/${A}", "A=1"][..], &["/m/1 /n/1"][..]),
        (&["$A", "A=1\nA=2"], &["1", "2"]),
        (&["$A$B", "A=1 B=2"], &["1$B", "12"]),
        (&["${A:-${B:-x}}y"], &["${B:-x}y", "xy"]),
        (&["${A-x} ${B:+y}"], &["x ${B:+y}", "x y"]),
        (&["$A", "A=x y;z"], &["x", "x y"]),
        (&["$A ${#A} $1 $$ $", "A=x"], &["x ${#A} $1 $$ $"]),
        (&["$AB ${B}", "A=1"], &[]),
        (&["$A", "A=$A:x\nB=$A"], &[]),
        (&["$A", "A=", "--a=1"], &[]),
        (&["$(x) $", "[ y == 1 ]"], &[]),
        (&["/m/{a,b}/x {c}"], &["/m/a/x {c}", "/m/b/x {c}"]),
        (&["{a,{b,c}}"], &["a", "b", "c", "{a,b}", "{a,c}"]),
        (&["/m/$A", "A=x{1,2}"], &["/m/x", "A=x1", "A=x2"]),
        (&["${A,,} {a:1,b:2} { x,y; } {}"], &[]),
    ] {
        assert_eq!(filled(texts), Some(want.iter().map(|text| text.to_string()).collect()), "{texts:?}");
    }
    assert_eq!(filled(&["A=x$B", "B=y$A"]), None);
}

/// A folder said by its own dot is that folder said to its end, whatever mark is behind it, and a step up stays one.
#[test]
fn a_folder_said_by_its_own_dot_is_said_to_its_end() {
    for (text, want) in [
        ("cd /m/M/.; serve", "cd /m/M/; serve"),
        ("cd $S/./ && x", "cd $S/ && x"),
        ("cd M/. ", "cd M/ "),
        ("M/.", "M"),
        ("cd ../. x/..", "cd ../ x/.."),
        ("/m/.hidden/a.gguf ./x", "/m/.hidden/a.gguf ./x"),
    ] {
        assert_eq!(BuildTexts::plain_text(text), want, "{text}");
    }
}
