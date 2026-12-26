#!/usr/bin/env python3
"""No test of the controller falls out of both halves of its tests (#759).

The `rust` job has 4 GiB, and its highest point is one compiler: rust/crates/admin with all its tests. So the job builds those tests in two
halves, one after the other (.gitlab-ci.yml): `--features admin/half_one`, then `--features half_two`. The program itself is in both. With
neither feature every test is built: a developer's `cargo test` is what it always was.

A module of tests says its half on the line over its `#[cfg(test)]`, and the mark names the half it is NOT in:

    #[cfg(not(feature = "half_two"))]     a module of the first half
    #[cfg(not(feature = "half_one"))]     a module of the second

So a mark forgotten loses nothing: the module is in both halves, its tests run twice, and this guard names it. The half is told by the folder
(`Halves.SECOND`), not by hand.

What fails:
- a module of tests with no mark, or with the mark of the other half; a test that stands in no module of tests: both halves run it;
- any other word on the halves: two marks on one module, a mark on an item of the program or inside a module of tests, one written in a form of
  its own, any at all outside of admin/src: only the first half builds admin/tests. That is how a test leaves both halves, and then both of them
  pass without it;
- a mark that leaves no half: a `#[path]` leads to its file from a module of the other half, or main.rs alone does and the mark is the second's;
- a helper that both halves call (`Halves.BOTH`) with a mark, a test in it without one of its own, a name of BOTH that is no longer there;
- a file under admin/src that no `mod` names: the compiler never sees it, so its tests are in neither half;
- what is a mistake only for a build of both halves at once, which the job does not make: one file that a module of each half opens (clippy's
  `duplicate_mod`), and in the code of one half an `impl` for a type or a trait that is of both: with its like in the other half a developer's
  `cargo test` does not compile;
- a crate without the two features, with any other word on them in its Cargo.toml (on by default, a test that needs one), or without the refusal
  of both at once: `--all-features` would leave out almost every test there is, and pass;
- a module or a test whose last line is not seen, because its brackets do not close as `cargo fmt` writes them.

That the job runs both halves is pinned word for word by scripts/check_ci_merge.py.

`--fix` writes the marks that are missing or wrong. A half that does not compile while a plain `cargo test` does calls a helper of the other half:
name the helper in BOTH, then `--fix`. Negative self-test: scripts/test_guards_fail.py (--only check_test_halves).

Run: python3 scripts/check_test_halves.py [--fix]
"""
import posixpath
import re
import sys
from collections import defaultdict
from functools import cached_property
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _code_words import RustWords  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent


class Unclosed(Exception):
    """A thing whose last line is not seen."""


class Declared(NamedTuple):
    """A `mod` as its file says it: its line, its name, the files its text may stand in (none: a block, here), and the line of the
    `#[cfg(test)]` over it (None: a module of the program)."""

    line: int
    name: str
    files: tuple
    test: int | None


class RustFile:
    """One file of the crate, read by its lines: `cargo fmt --check` keeps an attribute and a `mod` each on a line of its own."""

    MOD = re.compile(r"\s*(?:pub(?:\([a-z: ]+\))? )?mod (\w+)(;| \{)")
    PATH = re.compile(r'\s*#\[path = "([^"]+)"\]')
    TESTS = re.compile(r"\s*#\[cfg\(.*\btest\b.*\)\]")
    TEST = re.compile(r"\s*#\[test\](?: *//.*)?$")
    #: A comment, a string raw or plain, a letter in quotes: read in one pass, so that a quote inside of one opens none of the others.
    ASIDE = re.compile(rf"""//[^\n]*|/\*.*?\*/|\b{RustWords.RAW.pattern}.*?"\1|"(?:\\.|[^"\\])*"|{RustWords.CHAR.pattern}""", re.S)
    #: Stands first on a line that begins inside of a comment or a string: its indent says nothing, and no thing begins there.
    INSIDE = "\0"
    #: What goes on with a thing at its own indent: its bracket, its arrow, its `where`, a call on its value.
    ON = re.compile(r"\s*(?:[)\]}>.]|->|where\b)")
    #: The first line of what has a body.
    BODY = re.compile(r"\s*(?:pub(?:\([a-z: ]+\))? )?(?:[a-z]+ +)*?(?:fn|const|static) ")
    #: A type or a trait where it is declared.
    KIND = r"\b(?:struct|enum|union|trait|type) "
    MADE = re.compile(rf"\s*(?:pub(?:\([a-z: ]+\))? )?(?:[a-z]+ +)*?{KIND}(\w+)")
    IMPL = re.compile(r"\s*(?:unsafe )?impl\b")

    def __init__(self, src, rel):
        self.rel = rel
        self.text = (src / rel).read_text(encoding="utf-8")
        self.lines = self.text.split("\n")

    @cached_property
    def code(self):
        """The lines with a blank for every letter of a comment and of a string."""
        return self.ASIDE.sub(lambda found: f"\n{self.INSIDE}".join(" " * len(line) for line in found.group().split("\n")), self.text).split("\n")

    def goes_on(self, at, last):
        """Whether a line at the indent of a thing that has come to its line `last` is still of that thing. Every other word and sign begins the
        next one, and so does a `{` or a `|` after an end."""
        text = self.code[at].lstrip()
        return bool(self.ON.match(text)) or text[0] in "{|" and not self.code[last].rstrip().endswith((";", "}"))

    def last(self, line):
        """The last line of the thing that begins on this one: an item, a field, a variant. `cargo fmt` writes what is inside of it deeper, and its
        brackets close on its lines: where they do not, the end is not known, and nobody guesses it (`Unclosed`)."""
        indent, last = len(self.code[line]) - len(self.code[line].lstrip()), line
        for at in range(line + 1, len(self.code)):
            text = self.code[at]
            if text[: indent + 1].strip() and text[0] != self.INSIDE and (text[:indent].strip() or not self.goes_on(at, last)):
                break
            if text.lstrip(self.INSIDE).strip():
                last = at
        whole = "".join(self.code[line : last + 1])
        if sum(map(whole.count, "([{")) != sum(map(whole.count, ")]}")):
            raise Unclosed(f"{self.rel}:{line + 1}: where this ends is not seen: its brackets do not close as `cargo fmt` writes them")
        return last

    @cached_property
    def bodies(self):
        """(first line, last line) of every function, constant and static."""
        return [(at, self.last(at)) for at, line in enumerate(self.code) if self.BODY.match(line)]

    def in_a_body(self, line):
        """Whether a line stands inside of a function, a constant or a static: nothing but the code there can use what is written there."""
        return any(first < line <= last for first, last in self.bodies)

    def in_an_impl_for(self, line):
        """Whether a line stands inside of an `impl` of a trait for a type."""
        return any(self.IMPL.match(text) and "for" in self.head(at) and line <= self.last(at) for at, text in enumerate(self.code[:line]))

    def made(self):
        """(its line, its name) for every type and trait the file declares."""
        return [(at, found.group(1)) for at, line in enumerate(self.code) if (found := self.MADE.match(line))]

    def head(self, line):
        """The words of an `impl`, up to its bracket or its `where`."""
        return re.findall(r"\w+", re.split(r"\{|\bwhere\b", "\n".join(self.code[line : self.last(line) + 1]))[0])

    def over(self, line):
        """(its line, its text) for each attribute and comment that stands over a line, the nearest first; one of several lines is one text."""
        at = line - 1
        while at >= 0:
            text = self.lines[at].strip()
            if text.endswith(")]") and not text.startswith("//"):
                while at > 0 and not text.startswith("#["):
                    at -= 1
                    text = self.lines[at].strip() + text
            if not text.startswith(("#[", "//")):
                return
            yield at, text
            at -= 1

    def declared(self):
        """Every `mod` of the file, a block's own among them."""
        folder, blocks, out = self.folder(), [], []
        for at, line in enumerate(self.lines):
            while blocks and at > blocks[-1][0]:
                blocks.pop()
            found = self.MOD.match(line)
            if not found:
                continue
            name, ends = found.groups()
            over = list(self.over(at))
            test = next((one for one, text in over if self.TESTS.match(text)), None)
            files = ()
            if ends == ";":
                said = next((found.group(1) for _, text in over if (found := self.PATH.match(text))), None)
                inside = "/".join(block for _, block in blocks)
                base = "/".join(part for part in (folder, inside) if part) if inside or said is None else self.rel.rpartition("/")[0]
                files = tuple(posixpath.normpath(posixpath.join(base, one)) for one in ([said] if said else [f"{name}.rs", f"{name}/mod.rs"]))
            else:
                blocks.append((self.last(at), name))
            out.append(Declared(at, name, files, test))
        return out

    def ends(self, line):
        """The last line of the item an attribute on this line stands over."""
        at = line
        while (word := self.lines[at].strip()).startswith(("#[", "//")):
            at = next(one for one in range(at, len(self.lines)) if self.lines[one].endswith(")]")) + 1 if word.endswith("(") else at + 1
        named = self.MOD.match(self.lines[at])
        return at if named and named.group(2) == ";" else self.last(at)

    def tests(self):
        return [at for at, line in enumerate(self.lines) if self.TEST.match(line)]

    def folder(self):
        """The folder the file's own modules stand in."""
        above, _, name = self.rel.rpartition("/")
        return above if name in ("mod.rs", "lib.rs", "main.rs") else self.rel[: -len(".rs")]


class Halves:
    """The halves of the tests of rust/crates/admin: the rule, the marks in the tree, and what of them does not hold."""

    CRATE = "rust/crates/admin"
    #: The folders of the second half; everything else is the first. The larger half is the one the job's memory has to hold: when the last line
    #: of this guard shows one far ahead, a folder moves here or away, and `--fix` writes its marks anew.
    SECOND = ("fleet", "topology", "routes")
    #: The helpers that tests of both halves call, and why: `file::module`. They are built in both, and each of their own tests has its mark.
    BOTH = {
        "lib.rs::tests": "the stand of the whole crate: the board, the machines and the clock that tests of every folder start from",
        "domain/runner/linked.rs::tests": "the fork the runners are held by: a test of a build in fleet and one of a runner's row both open it",
        "domain/runner/package/mod.rs::tests": "the catalogue read once for all the tests: the program's own reader takes it under `cfg(test)`",
        "models/part_index/mod.rs::tests": "`Sample` writes a model's file: the tests of a file's index and those of the memory plan read one",
        "fleet/server_cells.rs::fixtures": "it gives `ServerCells` the two ways a test saves a build: domain, models and cloud save theirs by them",
    }
    MARKS = {1: '#[cfg(not(feature = "half_two"))]', 2: '#[cfg(not(feature = "half_one"))]'}
    WORD = re.compile(r"\bhalf_(?:one|two)\b")
    #: All that the crate's Cargo.toml says of them.
    FEATURES = ["half_one = []", "half_two = []"]
    #: The line of lib.rs that refuses the two features at once; what follows it is a `compile_error!`.
    REFUSAL = '#[cfg(all(feature = "half_one", feature = "half_two"))]'

    def __init__(self, root=ROOT):
        self.crate = root / self.CRATE
        self.src = self.crate / "src"
        self.files = {rel: RustFile(self.src, rel) for rel in sorted(path.relative_to(self.src).as_posix() for path in self.src.rglob("*.rs"))}
        self.declared = {rel: file.declared() for rel, file in self.files.items()}
        halves = {mark: half for half, mark in self.MARKS.items()}
        #: {file: [(first line, last line, half)]}: what stands under each mark.
        self.marked = {rel: [(at, file.ends(at), halves[line.strip()]) for at, line in enumerate(file.lines) if line.strip() in halves]
                       for rel, file in self.files.items()}
        self.built = self.led_to()

    def half(self, rel):
        return 2 if rel.split("/")[0] in self.SECOND else 1

    def reached(self):
        """{file: whether it is a file of tests} for every file a `mod` leads to from lib.rs or main.rs."""
        out = {rel: False for rel in ("lib.rs", "main.rs") if rel in self.files}
        left = list(out)
        while left:
            rel = left.pop()
            opened = [one for one in self.declared[rel] if one.test is not None and not one.files]
            for one in self.declared[rel]:
                tests = out[rel] or one.test is not None or any(block.line < one.line for block in opened)
                for file in one.files:
                    if file in self.files and file not in out:
                        out[file] = tests
                        left.append(file)
        return out

    def both_tests(self, rel, module):
        """(file, line) of every test in a helper both halves call: in the file it names, or from its block to the file's end."""
        for file in [one for one in module.files if one in self.files] or [rel]:
            for at in self.files[file].tests():
                if module.files or at > module.line:
                    yield file, at

    def places(self):
        """{(file, line): the mark that belongs over that line, "" for none}: every module of tests, and every test of a helper of both."""
        out = {}
        for rel, modules in self.declared.items():
            for module in modules:
                if module.test is None:
                    continue
                both = f"{rel}::{module.name}" in self.BOTH
                out[rel, module.test] = "" if both else self.MARKS[self.half(rel)]
                if both:
                    out.update({place: self.MARKS[self.half(place[0])] for place in self.both_tests(rel, module)})
        return out

    def said(self, rel, line):
        """The marks that stand right over a line, the lowest first."""
        lines, out = self.files[rel].lines, []
        while line > 0 and self.WORD.search(lines[line - 1]):
            line -= 1
            out.append(line)
        return out

    def left_by_marks(self, rel, line):
        """The halves that the marks over a line, and over the modules around it in its file, leave to it."""
        return {1, 2}.intersection(*({half} for first, last, half in self.marked.get(rel, ()) if first <= line <= last))

    def led_to(self):
        """{file: the halves that build it}, for every file a `mod` leads to. Both build the library. The second is its tests alone (`--lib`), so what
        only main.rs leads to is in the first."""
        out = {"lib.rs": {1, 2}, "main.rs": {1}}
        left = list(out)
        while left:
            rel = left.pop()
            for one in self.declared.get(rel, ()):
                halves = out[rel] & self.left_by_marks(rel, one.line)
                for file in one.files:
                    if file not in out or not halves <= out[file]:
                        out[file] = halves | out.get(file, set())
                        left.append(file)
        return out

    def of(self, rel, line):
        """The halves that build a line of a file some `mod` leads to."""
        return self.built[rel] & self.left_by_marks(rel, line)

    def mark_problems(self):
        seen = set()
        for (rel, line), wanted in self.places().items():
            lines = self.files[rel].lines
            over = self.said(rel, line)
            seen.update((rel, one) for one in over)
            said = [lines[one].strip() for one in over]
            if said == ([wanted] if wanted else []):
                continue
            where = f"{self.CRATE}/src/{rel}:{line + 1}"
            if not wanted:
                yield f"{where}: a helper of BOTH has a mark: the half without it does not compile"
            elif not said:
                yield f"{where}: tests with no mark of their half: they are built and run in both. The line over it is {wanted}"
            elif len(said) > 1:
                yield f"{where}: {len(said)} marks on one place: these tests are in neither half. The one line over it is {wanted}"
            else:
                yield f"{where}: the mark is {said[0]}, and this folder's is {wanted}"
        for rel, file in self.files.items():
            for at, line in enumerate(file.lines):
                if self.WORD.search(line) and (rel, at) not in seen and not (rel == "lib.rs" and line.strip() == self.REFUSAL):
                    yield (f"{self.CRATE}/src/{rel}:{at + 1}: a word on the halves where none belongs: what stands under it may be in neither. "
                           "A mark stands only over the `#[cfg(test)]` of a module")
        for path in sorted(self.crate.rglob("*.rs")):
            for at, line in enumerate(path.read_text(encoding="utf-8").split("\n") if self.src not in path.parents else ()):
                if self.WORD.search(line):
                    yield (f"{self.CRATE}/{path.relative_to(self.crate).as_posix()}:{at + 1}: a word on the halves outside of admin/src: only the "
                           "first half builds this file, and what stands under a mark here may be in neither")

    def twice_opened(self):
        """A file that a module of each half opens: clippy reads one half at a time and cannot call it `duplicate_mod`."""
        opened = defaultdict(list)
        for rel, modules in self.declared.items():
            for one in modules if rel in self.built else ():
                for file in one.files:
                    opened[file].append((rel, one.line))
        for file, places in opened.items():
            if file in self.files and len(places) > 1 and not set.intersection(*(self.of(*place) for place in places)):
                yield (f"{self.CRATE}/src/{file}: modules of both halves open this file, and clippy, which reads one half at a time, cannot call it "
                       f"`duplicate_mod`: {', '.join(f'{rel}:{line + 1}' for rel, line in places)}. Open it once, from a module of BOTH")

    def nearest(self, rel, places):
        """Of the places that declare one name, those in the files whose path begins as this one's does for longest: many tests have a `Stand`."""
        alike = [len(posixpath.commonpath([rel, file])) for file, _ in places]
        return [place for place, long in zip(places, alike) if long == max(alike)]

    def shared_impls(self):
        """An `impl` in the code of one half with no type and no trait of that half in its head: its like in the other half compiles too, and the
        two together do not. A file's own type is not in question: another file's `impl` for it is named here."""
        apart = [(rel, line, file.head(line)) for rel, file in self.files.items() if rel in self.built for line, text in enumerate(file.lines)
                 if file.IMPL.match(text) and len(self.of(rel, line)) == 1 and file.IMPL.match(file.code[line])]
        apart = [(rel, line, names) for rel, line, names in apart if not any(name in names for _, name in self.files[rel].made())]
        said = re.compile(rf"{RustFile.KIND}(?:{'|'.join({name for _, _, names in apart for name in names})})\b")
        made = defaultdict(list)
        for rel, file in self.files.items():
            for line, name in file.made() if rel in self.built and said.search(file.text) else ():
                made[name].append((rel, line))
        for rel, line, names in apart:
            if not any(all(len(self.of(*place)) == 1 for place in self.nearest(rel, made[name])) for name in names if name in made):
                yield (f"{self.CRATE}/src/{rel}:{line + 1}: an `impl` in the code of one half for a type of both: with its like in the other half "
                       "`cargo test` does not compile. Write a function that takes the type, or move this to the code both halves are built with")

    def half_problems(self):
        """What no half builds, and a test that both run. Asked when every mark is where it belongs."""
        for rel, file in self.files.items():
            for line, _, half in self.marked[rel]:
                if not self.of(rel, line):
                    yield (f"{self.CRATE}/src/{rel}:{line + 1}: no half builds what stands under this mark: it is the mark of half {half}, and what "
                           "leads to this file is not in that half")
            for line in file.tests():
                if len(self.of(rel, line)) == 2:
                    yield f"{self.CRATE}/src/{rel}:{line + 1}: both halves run this test: it stands in no module of tests"

    def tree_problems(self, reached):
        for rel in self.files:
            if rel not in reached:
                yield f"{self.CRATE}/src/{rel}: no `mod` names this file: it is not compiled, and its tests are in neither half"
        there = {f"{rel}::{one.name}" for rel, modules in self.declared.items() for one in modules if one.test is not None}
        for name in self.BOTH:
            if name not in there:
                yield f"BOTH names {name}, and there is no such module of tests: take it off the list"
        cargo = [line for line in (self.crate / "Cargo.toml").read_text(encoding="utf-8").split("\n") if self.WORD.search(line)]
        if cargo != self.FEATURES:
            yield f"{self.CRATE}/Cargo.toml: of the halves it says {self.FEATURES} under [features], and no more. It has {cargo}"
        lines = self.files["lib.rs"].lines
        if not any(line == self.REFUSAL and after.startswith("compile_error!(") for line, after in zip(lines, lines[1:])):
            yield f"{self.CRATE}/src/lib.rs: both features at once must not compile: {self.REFUSAL} over a compile_error!"

    def problems(self, reached):
        return [*self.mark_problems(), *self.tree_problems(reached)] or [*self.half_problems(), *self.twice_opened(), *self.shared_impls()]

    def sizes(self, reached):
        """{half: lines of tests}: files of tests whole, a block of tests to its file's end."""
        out = {1: 0, 2: 0}
        for rel, tests in reached.items():
            lines = self.files[rel].lines
            begins = 0 if tests else min((one.test for one in self.declared[rel] if one.test is not None and not one.files), default=len(lines))
            out[self.half(rel)] += len(lines) - begins
        return out

    def fix(self):
        """Write the marks as the rule says them. A word on the halves in a form of its own is left for the guard to name."""
        written = 0
        places = {}
        for (rel, line), wanted in self.places().items():
            places.setdefault(rel, []).append((line, wanted))
        for rel, rows in places.items():
            lines = list(self.files[rel].lines)
            for line, wanted in sorted(rows, reverse=True):
                over = [one for one in self.said(rel, line) if lines[one].strip() in self.MARKS.values()]
                if [lines[one].strip() for one in over] == ([wanted] if wanted else []):
                    continue
                indent = lines[line][: len(lines[line]) - len(lines[line].lstrip())]
                lines[line:line] = [indent + wanted] if wanted else []
                for one in over:
                    del lines[one]
                written += 1
            if lines != self.files[rel].lines:
                (self.src / rel).write_text("\n".join(lines), encoding="utf-8")
        return written


def main(words):
    if words not in ([], ["--fix"]):
        sys.exit(__doc__)
    try:
        if words:
            print(f"test halves: marks written on {Halves().fix()} places")
        halves = Halves()
        reached = halves.reached()
        problems = halves.problems(reached)
    except Unclosed as unclosed:
        print(f"test halves: FAILED, {Halves.CRATE}/src/{unclosed}")
        return 1
    if problems:
        print(f"test halves: FAILED, {len(problems)} (`--fix` writes the marks)", *problems, sep="\n  - ")
        return 1
    modules = sum(1 for rows in halves.declared.values() for one in rows if one.test is not None)
    first, second = halves.sizes(reached).values()
    print(f"test halves: ok, {modules} modules of tests, {first} lines in the first half, {second} in the second")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
