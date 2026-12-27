#!/usr/bin/env python3
"""Clippy over the controller's tests in halves lets no unused thing pass (issue #759): scripts/ci_clippy.py on a crate the size of a hand.

The crate has what the controller has: a program, two folders of tests, one in each half, helpers that both halves are built with, and a test in
`tests/`, for which the run of the first half builds the program without its tests and says of it again what the first run said. A line
that ends with `// planted` is a thing nothing uses, one for each way a comparison of two lists alone would lose it; without those lines
clippy has to pass, though each half leaves a helper of the other unused.

`Rule` needs no compiler: a stand-in for cargo says what `SAYS` has, what clippy says of the crate in each run. `Compiler` asks the real one and
holds it to the same table, so a new Rust that says it otherwise fails here and not in silence. With no cargo it is skipped: the image of the
`checks` job has none, and the `rust` job runs it by name. `Ends` is where a thing of a Rust file ends: the rule stands on it.

Run: python3 scripts/test_ci_clippy.py [Rule | Ends | Compiler]
"""
import contextlib
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from typing import NamedTuple
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_test_halves import RustFile, Unclosed  # noqa: E402
from ci_clippy import ROOT, Clippy, Unused  # noqa: E402

CARGO_TOML = '[package]\nname = "{}"\nversion = "0.1.0"\nedition = "2024"\n'
TREE = {
    "Cargo.toml": '[workspace]\nresolver = "3"\nmembers = ["crates/admin", "crates/rules"]\n',
    "Cargo.lock": 'version = 4\n\n[[package]]\nname = "admin"\nversion = "0.1.0"\n\n[[package]]\nname = "rules"\nversion = "0.1.0"\n',
    "crates/rules/Cargo.toml": CARGO_TOML.format("rules"),
    "crates/admin/Cargo.toml": CARGO_TOML.format("admin") + "\n[features]\nhalf_one = []\nhalf_two = []\n",
    "crates/rules/src/lib.rs": """//! Another crate.
/// Twice.
pub fn twice(one: u8) -> u8 {
    one * 2
}
#[cfg(test)]
mod tests {
    fn of_another_crate() {} // planted
    #[test]
    fn it_doubles() {
        assert_eq!(super::twice(2), 4);
    }
}
""",
    "crates/admin/src/lib.rs": """//! The controller.
mod fleet;
#[cfg(test)]
mod help;
mod store;
/// Its one act.
pub fn run() -> u8 {
    store::keep() + fleet::start()
}
""",
    "crates/admin/tests/contract.rs": """//! The program from outside.
#[test]
fn it_runs() {
    assert_eq!(admin::run(), 2);
}
""",
    "crates/admin/src/store.rs": """pub fn keep() -> u8 {
    1
}
pub fn of_the_program() {} // planted
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    use crate::help;
    help::counts!(here);
    #[test]
    fn it_keeps() {
        super::of_the_program(); // planted
        assert_eq!(super::keep(), help::shelf().read);
        assert_eq!(help::shelf().taller(), 2);
        assert!(help::shelf() == 1);
        assert_eq!(help::Kind::told(), 1);
        assert_eq!(help::Pair(1, 2).0, 1); // planted
        assert_eq!(help::left::same(), 1);
    }
    #[test]
    fn it_counts() {
        let here = here::Count { ones: 1, twos: 2 };
        let first = help::of_the_first::Count { ones: 1, twos: 2 };
        assert_eq!(here.ones + here.twos, first.ones + first.twos);
        assert_eq!(help::of_both::Count { ones: 1, twos: 2 }.ones, 1);
    }
    #[test]
    fn it_talks() {
        assert_eq!(help::Talks::low(&help::stand()), 1);
        assert_eq!(help::Halved::default().left, 0);
        let whole = help::Whole::default();
        assert_eq!(whole.left + whole.right, 0);
        assert!(whole == 0);
        let named = help::Named::Holds {
            held: 1,
            of_a_named_kind: 2, // planted
        };
        let help::Named::Holds { held, .. } = named;
        assert_eq!(held + help::Given::default().taken, 1);
        assert_eq!(help::to_the_first() + help::to_one_half(), 2);
    }
    fn of_the_first_half() {} // planted
}
""",
    "crates/admin/src/fleet.rs": """pub fn start() -> u8 {
    1
}
#[cfg(not(feature = "half_one"))]
#[cfg(test)]
mod tests;
""",
    "crates/admin/src/fleet/tests.rs": """use crate::help;
help::counts!(here);
help::counts!(of_nobody); // planted
#[test]
fn it_starts() {
    assert_eq!(super::start(), help::one());
    assert_eq!(help::right::same(), 1);
}
#[test]
fn it_counts() {
    let here = here::Count { ones: 1, twos: 2 };
    let second = help::of_the_second::Count { ones: 1, twos: 2 };
    assert_eq!(here.ones + here.twos, second.ones + second.twos);
    assert_eq!(help::of_both::Count { ones: 1, twos: 2 }.twos, 2);
}
#[test]
fn it_talks() {
    assert_eq!(help::Talks::high(&help::stand()), 2);
    assert_eq!(help::Halved::default().right, 0);
    assert_eq!(help::to_the_second(), 1);
}
fn of_the_second_half() {} // planted
""",
    "crates/admin/src/help.rs": """use std::fmt::{
    Debug,
    Display, // planted
};
macro_rules! of_no_line { () => {}; } // planted
macro_rules! counts {
    ($name:ident) => {
        pub mod $name {
            pub struct Count {
                pub ones: u8,
                pub twos: u8,
            }
        }
    };
}
pub(crate) use counts;
counts!(of_the_first);
counts!(of_the_second);
counts!(of_both);
counts!(of_no_half); // planted
pub mod left {
    pub fn same() -> u8 {
        1
    }
}
pub mod right {
    pub fn same() -> u8 {
        1
    }
}
pub struct Shelf {
    pub read: u8,
    pub never_read: u8, // planted
}
pub fn shelf() -> Shelf {
    fn of_a_helper() {} // planted
    Shelf {
        read: 1,
        never_read: 2, // planted
    }
}
pub fn one() -> u8 {
    1
}
impl Shelf {
    pub fn taller(self) -> u8 {
        const OF_A_METHOD: u8 = 1; // planted
        self.read + 1
    }
}
impl PartialEq<u8> for Shelf {
    fn eq(&self, other: &u8) -> bool {
        fn of_a_trait() {} // planted
        self.read == *other
    }
}
pub struct Pair(pub u8, pub u8); // planted
pub enum Kind {
    Plain,
    With {
        kept: u8,
        of_a_variant: u8, // planted
    },
}
impl Kind {
    pub fn told() -> u8 {
        let with = Kind::With {
            kept: 1,
            of_a_variant: 2, // planted
        };
        [Kind::Plain, with].iter().map(|one| if let Kind::With { kept, .. } = one { *kept } else { 0 }).sum()
    }
}
pub trait Talks {
    fn low(&self) -> u8;
    fn high(&self) -> u8;
    fn of_no_call(&self) -> u8; // planted
}
pub fn stand() -> impl Talks {
    struct Inside {
        lowest: u8,
        highest: u8,
        of_no_method: u8, // planted
    }
    impl Inside {
        fn above(&self) -> u8 {
            self.highest
        }
    }
    impl Talks for Inside {
        fn low(&self) -> u8 {
            self.lowest
        }
        fn high(&self) -> u8 {
            self.above()
        }
        fn of_no_call(&self) -> u8 { self.of_no_method } // planted
    }
    Inside {
        lowest: 1,
        highest: 2,
        of_no_method: 3, // planted
    }
}
macro_rules! shelves {
    ($name:ident) => {
        #[derive(Default)]
        pub struct $name {
            pub left: u8,
            pub right: u8,
            pub of_a_named_shelf: u8, // planted
        }
    };
}
shelves!(Halved);
shelves!(Whole);
macro_rules! writes { () => { fn of_a_macro() {} }; } // planted
macro_rules! equals {
    ($name:ident) => {
        impl PartialEq<u8> for $name {
            fn eq(&self, other: &u8) -> bool {
                writes!(); // planted
                self.left == *other
            }
        }
    };
}
equals!(Whole);
macro_rules! kinds {
    ($name:ident) => {
        pub enum $name {
            Holds {
                held: u8,
                of_a_named_kind: u8, // planted
            },
        }
    };
}
macro_rules! passes {
    ($name:ident) => {
        kinds!($name);
    };
}
passes!(Named);
macro_rules! wraps {
    (pub struct $name:ident { $($body:tt)* }) => {
        #[derive(Default)]
        pub struct $name {
            $($body)*
        }
    };
}
wraps! {
    pub struct Given {
        pub taken: u8,
        pub of_a_given_body: u8, // planted
    }
}
macro_rules! gives {
    ($($name:ident),*) => {
        $(
            pub fn $name() -> u8 {
                fn of_a_named_helper() {} // planted
                1
            }
        )*
    };
}
gives!(to_the_first, to_the_second);
gives!(to_one_half);
pub fn of_no_test() {} // planted
#[cfg(not(feature = "half_two"))]
#[test]
fn it_tells() {
    fn of_one_test() {} // planted
    let told: &dyn Debug = &1;
    assert_eq!(format!("{told:?}"), "1");
}
""",
}


class Said(NamedTuple):
    """A thing that clippy says nothing uses: its file, the words of its line before it, its own, and the lint. `part_of`: what the message says it is a
    part of, by the words before that and its own. `calls`: the file and the words of each call of a macro that wrote it, the nearest first."""

    file: str
    before: str
    word: str
    lint: str = "dead_code"
    part_of: tuple = ()
    calls: tuple = ()


HELP, STORE, FLEET = "admin/src/help.rs", "admin/src/store.rs", "admin/src/fleet/tests.rs"
COUNT = Said(HELP, "pub struct ", "Count")
HALVED, WHOLE, NAMED = (HELP, "shelves!(Halved);"), (HELP, "shelves!(Whole);"), ((HELP, "kinds!($name);"), (HELP, "passes!(Named);"))
TO_EACH, TO_ONE = (HELP, "gives!(to_the_first, to_the_second);"), (HELP, "gives!(to_one_half);")
#: What clippy says nothing uses, in each run. The runs are told by the half of the controller's tests in them, as in `Clippy.RUNS`.
SAYS = {
    None: [Said(STORE, "pub fn ", "of_the_program")],
    1: [
        Said("rules/src/lib.rs", "fn ", "of_another_crate"),
        Said(STORE, "pub fn ", "of_the_program"),
        Said(STORE, "fn ", "of_the_first_half"),
        Said(HELP, "    ", "Display", "unused_imports"),
        Said(HELP, "macro_rules! ", "of_no_line", "unused_macros"),
        COUNT._replace(calls=((HELP, "counts!(of_the_second);"),)),
        COUNT._replace(calls=((HELP, "counts!(of_no_half);"),)),
        Said(HELP, "pub ", "twos", part_of=("pub struct ", "Count"), calls=((HELP, "counts!(of_both);"),)),
        Said(HELP, "pub mod right {\n    pub fn ", "same"),
        Said(HELP, "    pub ", "never_read", part_of=("pub struct ", "Shelf")),
        Said(HELP, "    fn ", "of_a_helper"),
        Said(HELP, "pub fn ", "one"),
        Said(HELP, "const ", "OF_A_METHOD"),
        Said(HELP, "    fn ", "of_a_trait"),
        Said(HELP, "pub struct Pair(pub u8, ", "pub u8", part_of=("pub struct ", "Pair")),
        Said(HELP, "        ", "of_a_variant", part_of=("    ", "With")),
        Said(HELP, "fn ", "high", part_of=("pub trait ", "Talks")),
        Said(HELP, "fn ", "of_no_call", part_of=("pub trait ", "Talks")),
        Said(HELP, "        ", "highest", part_of=("struct ", "Inside")),
        Said(HELP, "        ", "of_no_method", part_of=("struct ", "Inside")),
        Said(HELP, "fn ", "above", part_of=("    ", "impl Inside")),
        Said(HELP, "pub ", "right", part_of=("shelves!(", "Halved"), calls=(HALVED,)),
        Said(HELP, "pub ", "of_a_named_shelf", part_of=("shelves!(", "Halved"), calls=(HALVED,)),
        Said(HELP, "pub ", "of_a_named_shelf", part_of=("shelves!(", "Whole"), calls=(WHOLE,)),
        Said(HELP, "{ fn ", "of_a_macro", calls=((HELP, "writes!();"), (HELP, "equals!(Whole);"))),
        Said(HELP, "        ", "of_a_named_kind", part_of=("            ", "Holds"), calls=NAMED),
        Said(HELP, "pub ", "of_a_given_body", part_of=("pub struct ", "Given")),
        Said(HELP, "fn ", "of_a_named_helper", calls=(TO_EACH,)),
        Said(HELP, "fn ", "of_a_named_helper", calls=(TO_ONE,)),
        Said(HELP, "gives!(to_the_first, ", "to_the_second", calls=(TO_EACH,)),
        Said(HELP, "pub fn ", "of_no_test"),
        Said(HELP, "    fn ", "of_one_test"),
    ],
    2: [
        Said(STORE, "pub fn ", "of_the_program"),
        Said(FLEET, "fn ", "of_the_second_half"),
        COUNT._replace(calls=((FLEET, "help::counts!(of_nobody);"),)),
        Said(HELP, "    ", "Debug", "unused_imports"),
        Said(HELP, "    ", "Display", "unused_imports"),
        Said(HELP, "macro_rules! ", "of_no_line", "unused_macros"),
        COUNT._replace(calls=((HELP, "counts!(of_the_first);"),)),
        COUNT._replace(calls=((HELP, "counts!(of_no_half);"),)),
        Said(HELP, "pub ", "ones", part_of=("pub struct ", "Count"), calls=((HELP, "counts!(of_both);"),)),
        Said(HELP, "pub mod left {\n    pub fn ", "same"),
        Said(HELP, "pub struct ", "Shelf"),
        Said(HELP, "pub fn ", "shelf"),
        Said(HELP, "pub fn ", "taller", part_of=("", "impl Shelf")),
        Said(HELP, "pub struct ", "Pair"),
        Said(HELP, "pub enum ", "Kind"),
        Said(HELP, "pub fn ", "told", part_of=("", "impl Kind")),
        Said(HELP, "fn ", "low", part_of=("pub trait ", "Talks")),
        Said(HELP, "fn ", "of_no_call", part_of=("pub trait ", "Talks")),
        Said(HELP, "        ", "lowest", part_of=("struct ", "Inside")),
        Said(HELP, "        ", "of_no_method", part_of=("struct ", "Inside")),
        Said(HELP, "pub ", "left", part_of=("shelves!(", "Halved"), calls=(HALVED,)),
        Said(HELP, "pub ", "of_a_named_shelf", part_of=("shelves!(", "Halved"), calls=(HALVED,)),
        Said(HELP, "shelves!(", "Whole", calls=(WHOLE,)),
        Said(HELP, "passes!(", "Named", calls=NAMED),
        Said(HELP, "pub struct ", "Given", calls=((HELP, "wraps! {"),)),
        Said(HELP, "fn ", "of_a_named_helper", calls=(TO_EACH,)),
        Said(HELP, "gives!(", "to_the_first", calls=(TO_EACH,)),
        Said(HELP, "gives!(", "to_one_half", calls=(TO_ONE,)),
        Said(HELP, "pub fn ", "of_no_test"),
    ],
}
#: Everything planted: nothing uses it, and clippy has to refuse it by name. Twice: what a macro writes for two calls. `Count` is of the code of one half
#: and of the code of both, the other two are of a call whose thing both halves use and of one whose thing the second does not.
PLANTED = sorted(["of_the_program", "of_another_crate", "of_the_first_half", "of_the_second_half", "of_one_test", "Display", "of_no_line", "never_read",
                  "of_no_test", "of_a_helper", "OF_A_METHOD", "of_a_trait", "of_a_variant", "pub u8", "Count", "Count", "of_no_call", "of_no_method",
                  "of_a_macro", "of_a_named_shelf", "of_a_named_shelf", "of_a_named_kind", "of_a_given_body", "of_a_named_helper",
                  "of_a_named_helper"])


class Crate(unittest.TestCase):
    """The crate on the disk, and clippy over it."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix="ci-clippy-")
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.texts = {}

    def write(self, name, text):
        self.texts[name] = text
        path = self.root / "rust" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def grown(self, planted):
        """Write the crate, with the planted lines or without them."""
        for name, text in TREE.items():
            lines = [line.removesuffix(" // planted") for line in text.splitlines(keepends=False) if planted or not line.endswith("// planted")]
            self.write(name, "\n".join(lines) + "\n")

    def place(self, file, before, word):
        """(file, line, column) of a word by the words before it; None: it is not planted."""
        file = f"crates/{file}"
        above, found, _ = self.texts[file].partition(before + word)
        above += before
        return (file, above.count("\n") + 1, len(above) - above.rfind("\n")) if found else None

    def says(self, half):
        """[(the crate, the thing)]: what the table has of a run, of the crate as it is written now. When a call gives a whole its name, the compiler says
        the call beside the whole, and not beside its part."""
        out = []
        for one in SAYS[half]:
            calls = [self.place(file, "", words) for file, words in one.calls]
            places = (self.place(one.file, one.before, one.word), *calls)
            if None not in places:
                whole = self.place(one.file, *one.part_of) if one.part_of else None
                named = whole and any(whole[:2] == call[:2] for call in calls)
                parts_of = ((whole, *([] if named else calls)),) if whole else ()
                out.append((one.file.partition("/")[0], Unused(one.lint, places, one.word, parts_of)))
        return out

    def judged(self, clippy):
        """(the exit code, the words it refuses, the whole output) of one run of the program."""
        said, told = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(said), contextlib.redirect_stderr(told):
            code = clippy.run()
        words = sorted(line.split("`")[1] for line in said.getvalue().splitlines() if line.startswith("error: "))
        return code, words, said.getvalue() + told.getvalue()


class Cargo:
    """A stand-in for cargo, first on the PATH while a test runs: it says what the table has of each run, in cargo's own form, and that the build is
    finished."""

    DONE = json.dumps({"reason": "build-finished", "success": True}) + "\n"

    def __init__(self, crate):
        self.crate, self.folder = crate, crate.root / "cargo-of-the-test"
        self.folder.mkdir()
        cargo = self.folder / "cargo"
        cargo.write_text("""#!/bin/sh
case "$*" in *half_two*) run=2 ;; *--tests*) run=1 ;; *) run=None ;; esac
cat "${0%/*}/$run.said"
exit "$(cat "${0%/*}/$run.ends")"
""", encoding="utf-8")
        cargo.chmod(0o755)
        path = mock.patch.dict(os.environ, {"PATH": f"{self.folder}{os.pathsep}{os.environ['PATH']}"})
        path.start()
        crate.addCleanup(path.stop)
        for half in SAYS:
            self.tell(half, "".join(self.message(*one) for one in crate.says(half)) + self.DONE)

    def tell(self, half, said, ends=0):
        """What the run of a half says, and the code it ends with."""
        (self.folder / f"{half}.said").write_text(said, encoding="utf-8")
        (self.folder / f"{half}.ends").write_text(str(ends), encoding="utf-8")

    def message(self, crate, one):
        spans = [self.span(one.places, one.word, True), *(self.span(places, "", False) for places in one.parts_of)]
        told = {"code": {"code": one.lint}, "message": "said", "rendered": "said\n", "spans": spans}
        source = self.crate.root / "rust/crates" / crate / "src/lib.rs"
        return json.dumps({"reason": "compiler-message", "target": {"src_path": str(source)}, "message": told}) + "\n"

    def span(self, places, word, primary):
        (file, line, column), *calls = places
        text = [{"text": " " * (column - 1) + word, "highlight_start": column, "highlight_end": column + len(word)}]
        return {"file_name": file, "line_start": line, "column_start": column, "is_primary": primary, "text": text,
                "expansion": {"span": self.span(calls, "", False)} if calls else None}


class Rule(Crate):
    def test_a_helper_of_the_other_half_is_no_mistake(self):
        self.grown(planted=False)
        Cargo(self)
        code, refused, said = self.judged(Clippy(self.root))
        self.assertEqual((code, refused), (0, []), said)
        self.assertIn("one half alone uses 26 things", said)

    def test_a_thing_nothing_uses_is_refused_wherever_it_stands(self):
        self.grown(planted=True)
        Cargo(self)
        code, refused, said = self.judged(Clippy(self.root))
        self.assertEqual((code, refused), (1, PLANTED), said)
        self.assertIn("`of_the_program`: no program uses it", said)
        self.assertEqual(said.count(": nothing uses it "), len(PLANTED) - 1, said)
        self.assertIn("`Count`, written by the macro called at rust/crates/admin/src/fleet/tests.rs:3: nothing uses it", said)

    def test_a_thing_whose_end_is_not_seen_is_no_pass(self):
        """A helper that the second half does not call loses its last bracket: what stands inside of it is not known, and nobody guesses it."""
        self.grown(planted=False)
        self.write("crates/admin/src/help.rs", self.texts["crates/admin/src/help.rs"].replace("        read: 1,\n    }\n}\n", "        read: 1,\n    }\n"))
        Cargo(self)
        code, _, said = self.judged(Clippy(self.root))
        self.assertEqual(code, 1, said)
        self.assertIn(f"rust/crates/admin/src/help.rs:{self.place(HELP, 'pub fn ', 'shelf')[1]}: where this ends is not seen", said)

    def test_a_run_counts_when_cargo_says_that_it_passed(self):
        self.grown(planted=False)
        cargo = Cargo(self)
        unknown = json.dumps({"reason": "compiler-message", "message": {"code": None, "message": "said", "rendered": "said\n", "spans": []}}) + "\n"
        for name, said, ends in (("nothing at all", "", 0), ("cut between two lines", unknown, 0), ("another exit code", cargo.DONE, 101),
                                 ("finished and failed", cargo.DONE.replace("true", "false"), 0)):
            for half in SAYS:
                with self.subTest(name, half=half):
                    cargo.tell(half, said, ends)
                    self.assertEqual(self.judged(Clippy(self.root))[0], 1)
                    cargo.tell(half, cargo.DONE)
        self.assertEqual(self.judged(Clippy(self.root))[0], 0)

    def test_words_that_do_not_read_stop_the_program(self):
        self.grown(planted=False)
        cargo = Cargo(self)
        nowhere = {"code": {"code": "dead_code"}, "message": "said", "rendered": "said\n", "spans": []}
        for name, said in (("a line cut in the middle", cargo.DONE[:20]),
                           ("an unused thing with no place", json.dumps({"reason": "compiler-message", "message": nowhere}) + "\n" + cargo.DONE)):
            with self.subTest(name), self.assertRaises(ValueError):
                cargo.tell(2, said)
                self.judged(Clippy(self.root))

    def test_the_runs_read_all_the_workspace_has(self):
        """`--all-targets` reads examples and benches too, and none of the runs does: the first one of them needs a run here."""
        crates = ROOT / "rust" / "crates"
        self.assertEqual([path for name in ("examples", "benches") for path in crates.glob(f"*/{name}")], [])
        self.assertEqual([path for path in crates.glob("*/Cargo.toml") if any(word in path.read_text() for word in ("[[example]]", "[[bench]]"))], [])


class Ends(unittest.TestCase):
    """Where a thing of a Rust file ends: `// ends: …` on its last line names it by the words of its first."""

    TEXT = r"""
#[derive(Debug)]
pub struct Shelf<T>
where
    T: Copy,
{
    pub read: T, // ends: pub read
    pub long: Vec<
        T,
    >, // ends: pub long
} // ends: pub struct Shelf
#[allow(dead_code, reason = "}")]
impl<T> Shelf<T>
where
    T: Copy,
{
    /// ) } brackets in a comment
    pub const SIGNS: &'static [char] = &[
        '(',
        '{', // }
    ]; // ends: pub const SIGNS
    pub fn full(
        read: T,
    ) -> Self {
        let said = r#"
}
{
"#;
        Self { read, long: said.lines().map(|_| read).collect() }
    } // ends: pub fn full
    fn told(&self) -> &str; // ends: fn told
} // ends: impl<T>
static LATE: LazyLock<u8> =
    LazyLock::new(|| 1); // ends: static LATE
static CHAIN: Chain = Chain {
    one: 1,
}
.with(2); // ends: static CHAIN
/* } a comment
after it */
pub mod inner {
    const TEXT: &str = "\
} { \"
"; // ends: const TEXT
    fn arrow(one: u8)
    -> u8 {
        const LIMIT: f64 = 9.2; // ends: const LIMIT
        (1.0 < LIMIT).into()
    } // ends: fn arrow
    fn adder() -> impl Fn(u8) -> u8 {
        fn more() -> u8 {
            1
        } // ends: fn more
        |one| one + more()
    } // ends: fn adder
    pub enum Kind {
        Plain, // ends: Plain
        With {
            part: u8, // ends: part
        }, // ends: With
    } // ends: pub enum Kind
} // ends: pub mod inner
"""

    def file(self, text):
        with tempfile.TemporaryDirectory(prefix="ends-") as folder:
            (Path(folder) / "text.rs").write_text(text, encoding="utf-8")
            return RustFile(Path(folder), "text.rs")

    def test_a_thing_ends_where_its_brackets_close(self):
        file = self.file(self.TEXT)
        ends = {at: line.partition(" // ends: ")[2] for at, line in enumerate(file.lines) if " // ends: " in line}
        self.assertEqual(len(ends), 19)
        for at, words in ends.items():
            with self.subTest(words):
                self.assertEqual(file.last(next(first for first, line in enumerate(file.lines) if words in line)), at)

    def test_an_end_that_is_not_seen_is_no_guess(self):
        for text in ("pub fn shelf() -> u8 {\nfn inside() {}\n    1\n}\n", "pub fn shelf() -> u8 {\n    1\n"):
            with self.subTest(text), self.assertRaises(Unclosed):
                self.file(text).last(0)

    def test_what_stands_inside_of_a_function_or_of_a_trait_for_a_type_is_told_from_what_stands_beside_it(self):
        file = self.file("""pub struct Shelf<const N: usize> {
    beside: [u8; N],
}
impl Shelf<1> {
    pub(crate) const fn beside() -> Self {
        struct Inside;
    }
    const BESIDE: u8 = {
        fn inside() {}
    };
}
static BESIDE: LazyLock<u8> = LazyLock::new(|| {
    fn inside() {}
});
fn beside() {}
impl Talks for Shelf<1> {
    fn talk(&self) {
        fn inside() {}
    }
}
impl Shelf<2> {
    fn beside() {}
}
""")
        self.assertEqual([at + 1 for at in range(len(file.lines)) if file.in_a_body(at)], [6, 7, 9, 10, 13, 14, 18, 19])
        self.assertEqual([at + 1 for at in range(len(file.lines)) if file.in_an_impl_for(at)], [17, 18, 19, 20])


@unittest.skipUnless(shutil.which("cargo"), "no cargo here: the `rust` job runs `Compiler` by name")
class Compiler(Crate):
    """The real cargo and the real compiler. What they say goes to a file and not beside the words of the job: a crate that does not compile is a part
    of the test, and its `error:` in the log of a job that passed would mislead who reads it. A test that fails shows it."""

    def setUp(self):
        super().setUp()
        self.log = tempfile.TemporaryFile("w+", encoding="utf-8")
        self.addCleanup(self.log.close)

    def grown(self, planted):
        super().grown(planted)
        shutil.copy(ROOT / "rust" / "rust-toolchain.toml", self.root / "rust")

    def judged(self, clippy):
        code, refused, said = super().judged(clippy)
        self.log.seek(0)
        return code, refused, said + self.log.read()

    def test_it_says_what_the_table_has(self):
        self.grown(planted=True)
        clippy = Clippy(self.root, self.log)
        with contextlib.redirect_stderr(io.StringIO()):
            for half, words in clippy.RUNS:
                with self.subTest(half=half):
                    passed, unused = clippy.read(words)
                    self.assertTrue(passed)
                    self.assertEqual({one for _, one in unused}, {one for _, one in self.says(half)})
        code, refused, said = self.judged(clippy)
        self.assertEqual((code, refused), (1, PLANTED), said)

    def test_with_nothing_planted_it_passes_and_any_other_lint_refuses(self):
        self.grown(planted=False)
        code, refused, said = self.judged(Clippy(self.root, self.log))
        self.assertEqual((code, refused), (0, []), said)
        tests = "crates/admin/src/fleet/tests.rs"
        self.write(tests, self.texts[tests] + "#[test]\nfn it_ends() {\n    let nobody = 1;\n}\n")
        code, refused, said = self.judged(Clippy(self.root, self.log))
        self.assertEqual((code, refused), (1, []), said)
        self.assertIn("unused variable: `nobody`", said)


if __name__ == "__main__":
    unknown = [name for name in sys.argv[1:] if name[:1] != "-" and name.split(".")[0] not in globals()]
    if unknown:
        # unittest would end with 1, as for a test that failed: scripts/test_guards_fail.py must tell the two apart (#789).
        print(f"test_ci_clippy: no tests are named {', '.join(unknown)}", file=sys.stderr)
        sys.exit(2)
    unittest.main()
