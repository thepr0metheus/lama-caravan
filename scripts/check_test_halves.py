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
- a module of tests with no mark, or with the mark of the other half;
- any other word on the halves: two marks on one module, a mark on an item of the program or inside a module of tests, one written in a form of
  its own. That is how a test leaves both halves, and then both of them pass without it;
- a helper that both halves call (`Halves.BOTH`) with a mark, a test in it without one of its own, a name of BOTH that is no longer there;
- a file under admin/src that no `mod` names: the compiler never sees it, so its tests are in neither half;
- a crate without the two features, with one of them on by default, or without the refusal of both at once: `--all-features` would leave out
  almost every test there is, and pass.

That the job runs both halves is pinned word for word by scripts/check_ci_merge.py.

`--fix` writes the marks that are missing or wrong. A half that does not compile while a plain `cargo test` does calls a helper of the other half:
name the helper in BOTH, then `--fix`. Negative self-test: scripts/test_guards_fail.py (--only check_test_halves).

Run: python3 scripts/check_test_halves.py [--fix]
"""
import re
import sys
import tomllib
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent


class Declared(NamedTuple):
    """A `mod` as its file says it: its line, its name, the files its text may stand in (none: a block, here), and the line of the
    `#[cfg(test)]` over it (None: a module of the program)."""

    line: int
    name: str
    files: tuple
    test: int | None


class RustFile:
    """One file of the crate, read by its lines: `cargo fmt --check` keeps an attribute and a `mod` each on a line of its own."""

    MOD = re.compile(r"(\s*)(?:pub(?:\([a-z: ]+\))? )?mod (\w+)(;| \{)")
    PATH = re.compile(r'\s*#\[path = "([^"]+)"\]')
    TESTS = re.compile(r"\s*#\[cfg\(.*\btest\b.*\)\]")

    def __init__(self, src, rel):
        self.rel = rel
        self.lines = (src / rel).read_text(encoding="utf-8").split("\n")

    def over(self, line):
        """The lines of the attributes and comments that stand over a line, the nearest first; an attribute of several lines is all of them."""
        at = line - 1
        while at >= 0:
            word = self.lines[at].strip()
            if word == ")]":
                while at > 0 and not self.lines[at].strip().startswith("#["):
                    yield at
                    at -= 1
            elif not word.startswith(("#[", "//")):
                return
            yield at
            at -= 1

    def declared(self):
        """Every `mod` of the file, a block's own among them."""
        folder, blocks, out = self.folder(), [], []
        for at, line in enumerate(self.lines):
            while blocks and line == blocks[-1][0] + "}":
                blocks.pop()
            found = self.MOD.match(line)
            if not found:
                continue
            indent, name, ends = found.groups()
            over = [(one, self.lines[one]) for one in self.over(at)]
            test = next((one for one, said in over if self.TESTS.match(said)), None)
            files = ()
            if ends == ";":
                said = next((found.group(1) for _, text in over if (found := self.PATH.match(text))), None)
                inside = "/".join(block for _, block in blocks)
                base = "/".join(part for part in (folder, inside) if part) if inside or said is None else self.rel.rpartition("/")[0]
                files = tuple(f"{base}/{one}".lstrip("/") for one in ([said] if said else [f"{name}.rs", f"{name}/mod.rs"]))
            else:
                blocks.append((indent, name))
            out.append(Declared(at, name, files, test))
        return out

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
    #: The line of lib.rs that refuses the two features at once; what follows it is a `compile_error!`.
    REFUSAL = '#[cfg(all(feature = "half_one", feature = "half_two"))]'

    def __init__(self, root=ROOT):
        self.crate = root / self.CRATE
        self.src = self.crate / "src"
        self.files = {rel: RustFile(self.src, rel) for rel in sorted(path.relative_to(self.src).as_posix() for path in self.src.rglob("*.rs"))}
        self.declared = {rel: file.declared() for rel, file in self.files.items()}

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
            for at, line in enumerate(self.files[file].lines):
                if line.strip() == "#[test]" and (module.files or at > module.line):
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

    def tree_problems(self, reached):
        for rel in self.files:
            if rel not in reached:
                yield f"{self.CRATE}/src/{rel}: no `mod` names this file: it is not compiled, and its tests are in neither half"
        there = {f"{rel}::{one.name}" for rel, modules in self.declared.items() for one in modules if one.test is not None}
        for name in self.BOTH:
            if name not in there:
                yield f"BOTH names {name}, and there is no such module of tests: take it off the list"
        features = tomllib.loads((self.crate / "Cargo.toml").read_text(encoding="utf-8")).get("features", {})
        if features.get("half_one") != [] or features.get("half_two") != [] or any(self.WORD.search(one) for one in features.get("default", [])):
            yield f"{self.CRATE}/Cargo.toml: [features] needs half_one = [] and half_two = [], neither of them in `default`"
        lines = self.files["lib.rs"].lines
        if not any(line == self.REFUSAL and after.startswith("compile_error!(") for line, after in zip(lines, lines[1:])):
            yield f"{self.CRATE}/src/lib.rs: both features at once must not compile: {self.REFUSAL} over a compile_error!"

    def problems(self, reached):
        return [*self.mark_problems(), *self.tree_problems(reached)]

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
    if words:
        print(f"test halves: marks written on {Halves().fix()} places")
    halves = Halves()
    reached = halves.reached()
    problems = halves.problems(reached)
    if problems:
        print(f"test halves: FAILED, {len(problems)} (`--fix` writes the marks)", *problems, sep="\n  - ")
        return 1
    modules = sum(1 for rows in halves.declared.values() for one in rows if one.test is not None)
    first, second = halves.sizes(reached).values()
    print(f"test halves: ok, {modules} modules of tests, {first} lines in the first half, {second} in the second")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
