//! The paths a text says behind a folder nobody says, word by word.

use super::*;

/// What is said behind such folders in `text`: where each path begins there, and those with their steps taken.
fn behind(text: &str) -> Vec<String> {
    behind_all(&[text], false)
}

/// The same of the texts of one build, which works in a folder nobody says where `goes_anywhere`.
fn behind_all(texts: &[&str], goes_anywhere: bool) -> Vec<String> {
    let texts: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
    Unsaid::of(&texts, goes_anywhere).iter().flat_map(Unsaid::behind).map(str::to_string).collect()
}

#[test]
fn a_path_behind_a_folder_nobody_says_goes_on_to_the_end_of_its_line() {
    for (text, want) in [
        ("--dir ../a/b --x 1", &["a/b --x 1"][..]),
        ("../../a", &["a"]),
        ("--dir=../a", &["a"]),
        ("./../a", &["a"]),
        ("~/../a", &["a"]),
        ("$S/a/b", &["a/b"]),
        ("${S}a/b", &["a/b", "b"]),
        ("$(cat s)/a", &["a"]),
        ("/m/*/a", &["a"]),
        ("$S/a/$T/b", &["a/$T/b", "b"]),
        ("/m/a,../b", &["b"]),
        ("$S/a\n../b", &["a\n../b", "b"]),
    ] {
        assert_eq!(behind(text), want, "{text}");
    }
    for none in [
        "/m/a/b",
        "a/b",
        "./a",
        "~/a",
        "/m/a/../b",
        "a/../b",
        "/m/a b/../c",
        "/m/a b/c/../../d",
        "{\"x\": {\"y\": 1}, \"z\": 2}",
        "$S",
        "..",
        "$S/",
        "(a) b",
    ] {
        let said: Vec<String> = behind(none).into_iter().filter(|rest| !rest.is_empty()).collect();
        assert_eq!(said, Vec::<String>::new(), "negative: {none}");
    }
}

/// A mark, a dash or a second space ends the path, or is of a folder's name (#768): `a,b/../Q8` was read to the comma alone, and the folder it leads to was
/// nobody's. The step behind such a letter is taken, but for one: where a space parts it from the path and no name is said behind it, it is another word's, and
/// would say all of the folder above.
#[test]
fn the_steps_up_in_such_a_path_are_taken_and_those_of_another_word_say_a_name_or_nothing() {
    for (text, want) in [
        ("$S/a/x/../b", &["a/x/../b", "a/b"][..]),
        ("$S/a/x/y/../../b --z", &["a/x/y/../../b --z", "a/x/../b --z", "a/b --z"]),
        ("$S/a/b/..", &["a/b/..", "a"]),
        ("$S/a/b/..; c x/../y", &["a/b/..; c x/../y", "a; c x/../y", "y"]),
        ("$S/a/b/..; c x/..", &["a/b/..; c x/..", "a; c x/.."]),
        ("$S/a/b/../ --z", &["a/b/../ --z", "a/ --z"]),
        ("$S/x/../../a", &["x/../../a", "a", "../a", "a"]),
        ("$S/two words/../a", &["two words/../a", "a"]),
        ("$S/a/b c/../d", &["a/b c/../d", "a/d"]),
        ("$S/a/x/../b c/../d", &["a/x/../b c/../d", "a/b c/../d", "a/d"]),
        ("$S/ b/../d", &[" b/../d"]),
        ("$S/a --z x/../y", &["a --z x/../y", "y"]),
        ("$S/a --z x/../", &["a --z x/../"]),
        ("$S/a && x/../y", &["a && x/../y", "y"]),
        ("$S/a/b,c/../d", &["a/b,c/../d", "a/d"]),
        ("$S/a/b=c/../d", &["a/b=c/../d", "a/d"]),
        ("$S/a/-b/../d", &["a/-b/../d", "a/d"]),
        ("$S/a/b -c/../d", &["a/b -c/../d", "a/d"]),
        ("$S/a/b  c/../d", &["a/b  c/../d", "a/d"]),
        ("$S/a/b,c/x/../../d", &["a/b,c/x/../../d", "a/b,c/../d", "a/d"]),
        ("$S/a/b,c/../d; e/..", &["a/b,c/../d; e/..", "a/d; e/.."]),
        ("$S/a/b,c/..", &["a/b,c/..", "a"]),
        ("$S/a/-b/..", &["a/-b/..", "a"]),
        ("$S/a/b=c/../d/..", &["a/b=c/../d/..", "a/d/..", "a"]),
        ("$S/a/b -c/..", &["a/b -c/.."]),
        ("$S/a/b  c/..", &["a/b  c/.."]),
        ("$S/a/b,../..", &["a/b,../.."]),
        ("$S/a/b,$T/c/..", &["a/b,$T/c/..", "c/..", ""]),
        ("$S/,b/../d", &[",b/../d"]),
        ("$S/a\nx/../y", &["a\nx/../y"]),
        ("$S/a/b /m/../../y", &["a/b /m/../../y"]),
        ("$S/a/b ~/m/../../y", &["a/b ~/m/../../y", "y"]),
        ("$S/a/*/../b", &["a/*/../b", "b", "a/b"]),
        ("$S/a/${T}/../b", &["a/${T}/../b", "b", "a/b"]),
        ("$S/a/b/$T/../..", &["a/b/$T/../..", "a/b/..", "a"]),
        ("$S/a/b $T/../..", &["a/b $T/../.."]),
    ] {
        assert_eq!(behind(text), want, "{text}");
    }
    for before in ["", "b/"] {
        let past = |letters: usize| behind(&format!("$S/{before}{}/../a", "я".repeat(letters))).len();
        assert_eq!(
            (past(255), past(256)),
            (2, 1),
            "{before}: a name is 255 letters at most, however many bytes they are: the step past a longer one is not taken"
        );
    }
}

/// Every file of the library is looked for behind each such folder: a text of nothing but steps is not to say thousands of paths.
#[test]
fn a_text_of_many_steps_up_says_one_path_behind_them_all() {
    let steps = BuildTexts::STEPS;
    assert_eq!(behind(&format!("{}a/b", "../".repeat(steps))), ["a/b"]);
    let down_and_up = format!("$S{}{}/a", "/x".repeat(steps), "/..".repeat(steps));
    assert_eq!(behind(&down_and_up).len(), 1 + steps, "as it is said, and with each step taken");
}

/// Each text of a build is asked, and each place in it (#768): the folder nobody says may stand in the second text, and the step up behind the second of them.
#[test]
fn every_text_and_every_place_of_a_build_is_asked() {
    assert_eq!(behind_all(&["--top-k 40", "$S/a", "-x ../b"], false), ["a\n-x ../b", "b"]);
    assert_eq!(
        behind("$S/a -x $T/b/x/../c"),
        ["a -x $T/b/x/../c", "b/x/../c", "b/c"],
        "a step behind the second place is taken there"
    );
}

/// A folder the shell fills in is the one before the slash, and no word beside it is (#768): in `$LOG a/b` nothing is said of where `a` lies.
#[test]
fn a_value_in_the_word_before_leaves_the_next_path_as_it_is_said() {
    for none in ["-x $LOG a/b", "-x ${LOG} a/b", "$(log) a/b", "-x $LOG /m/a/b", "-x *.log a/b", ".. a/b"] {
        assert_eq!(behind(none), Vec::<String>::new(), "{none}");
    }
}

/// A build may go to work in a folder nobody says, and then a path with nothing before it lies there (#768). A folder said by its name is that one.
#[test]
fn a_build_that_goes_to_a_folder_nobody_says_works_anywhere() {
    for anywhere in [
        "cd $S",
        "cd $S && serve",
        "cd \"$S\"; serve",
        "bash -c \"cd $S; serve\"",
        "cd ${S}/; serve",
        "cd ..",
        "x; cd ../..",
        "cd -P $(cat s)",
        "cd /m/*/ && serve",
        "cd  $S",
        "(cd $S&&serve)",
        "cd /m/a && cd $S",
        "cd\t$S",
        "pushd $S",
        "chdir $S",
        "cd $S/.",
        "cd \"$S\"/./; serve",
        "cd ../.",
    ] {
        assert!(Unsaid::goes_anywhere(anywhere) && Unsaid::goes(anywhere), "{anywhere}");
    }
    for known in ["cd /m/a && serve $S", "cd $S/a", "cd ../a; serve ..", "cd ~", "x;cd a", "cd && serve $S"] {
        assert!(!Unsaid::goes_anywhere(known), "negative: {known}");
        assert!(Unsaid::goes(known), "it goes to a folder all the same: {known}");
    }
    for nowhere in ["cd", "cd ", "cd -", "abcd $S", "--cd $S", "serve cd-rom $S", "serve $S", "pushd", "popd $S", "cdx $S", ""] {
        assert!(!Unsaid::goes_anywhere(nowhere) && !Unsaid::goes(nowhere), "negative: {nowhere}");
    }
}

/// What lies in such a folder may be said by any word but a flag (#768): a folder of one name looks as a value does, and the build that says it needs it.
#[test]
fn a_path_with_nothing_before_it_lies_in_the_folder_the_build_works_in() {
    for (text, want) in [
        ("--dir a/b", &["a/b"][..]),
        ("--dir ./a/b", &["a/b"]),
        ("--dir ./-a/b", &["-a/b"]),
        ("--dir a", &["a"]),
        ("serve a", &["serve a", "a"]),
        ("-m x.gguf --port 1", &["x.gguf --port 1", "1"]),
        ("cd  a; x", &["cd  a; x", "a; x", "x"]),
        ("--dir=a/x/../b", &["a/x/../b", "a/b"]),
        ("--dir=\na b/x/../c", &["a b/x/../c", "b/x/../c", "a b/c", "b/c"]),
        ("a/b\nc", &["a/b\nc", "c"]),
    ] {
        assert_eq!(behind_all(&text.split('\n').collect::<Vec<_>>(), true), want, "{text}");
    }
    for none in ["/m/a/b", "~/a/b", "--a/b", "-5", ".hidden/a", "$A", "--dir=$A/", ".."] {
        let said: Vec<String> = behind_all(&[none], true).into_iter().filter(|rest| !rest.is_empty()).collect();
        assert_eq!(said, Vec::<String>::new(), "negative: {none}");
    }
    assert_eq!(behind_all(&["serve a/b"], false), Vec::<String>::new(), "negative: it goes nowhere");
}

/// The names of files that stand right behind such a folder: with a space in one or without, and none of a folder in it.
#[test]
fn a_file_said_right_behind_such_a_folder_is_told_by_its_name() {
    let files = |text: &str| {
        let said = Unsaid::of(&[text.to_string()], false);
        said.iter().flat_map(Unsaid::files).map(str::to_string).collect::<Vec<_>>()
    };
    assert_eq!(files("-m $D/x.gguf"), ["x.gguf"]);
    assert_eq!(files("-m $D/x.gguf --port 1"), ["x.gguf"]);
    assert_eq!(files("-m $D/two words.gguf --port 1"), ["two words.gguf"]);
    assert_eq!(files("-m $D/x/../y.gguf,../z.gguf"), ["y.gguf", "z.gguf"], "a step up on the way");
    assert_eq!(files("-m $D/x.gguf\ny.gguf"), ["x.gguf"], "a name ends with its line");
    for none in ["$D/a/x.gguf", "$D/x.gguf/a", "$D/a", "/m/x.gguf", "x.gguf", "$D/*.gguf"] {
        assert_eq!(files(none), Vec::<String>::new(), "negative: {none}");
    }
    let long = |letters: usize| files(&format!("$D/{}.gguf", "я".repeat(letters))).len();
    assert_eq!((long(250), long(251)), (1, 0), "a name is 255 letters at most, however many bytes they are");
}
