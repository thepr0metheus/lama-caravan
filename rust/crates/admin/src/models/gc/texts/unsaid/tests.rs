//! The paths a text says behind a folder nobody says, word by word.

use super::*;

/// What is said behind such folders in `text`: where each path begins there, and those with their steps taken.
fn behind(text: &str) -> Vec<String> {
    let said = Unsaid::of(&[text.to_string()]);
    let places = said.places.iter().map(|at| said.texts.split_at(*at).1.to_string());
    places.chain(said.stepped.iter().cloned()).collect()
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

#[test]
fn the_steps_up_in_such_a_path_are_taken_and_those_of_another_word_are_not() {
    for (text, want) in [
        ("$S/a/x/../b", &["a/x/../b", "a/b"][..]),
        ("$S/a/x/y/../../b --z", &["a/x/y/../../b --z", "a/x/../b --z", "a/b --z"]),
        ("$S/a/b/..", &["a/b/..", "a"]),
        ("$S/a/b/..; c x/../y", &["a/b/..; c x/../y", "a; c x/../y"]),
        ("$S/a/b/../ --z", &["a/b/../ --z", "a/ --z"]),
        ("$S/x/../../a", &["x/../../a", "a", "../a", "a"]),
        ("$S/two words/../a", &["two words/../a", "a"]),
        ("$S/a/b c/../d", &["a/b c/../d", "a/d"]),
        ("$S/a/x/../b c/../d", &["a/x/../b c/../d", "a/b c/../d", "a/d"]),
        ("$S/ b/../d", &[" b/../d"]),
        ("$S/a --z x/../y", &["a --z x/../y"]),
        ("$S/a && x/../y", &["a && x/../y"]),
        ("$S/a,x/../y", &["a,x/../y"]),
        ("$S/a\nx/../y", &["a\nx/../y"]),
        ("$S/a/*/../b", &["a/*/../b", "b"]),
    ] {
        assert_eq!(behind(text), want, "{text}");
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
