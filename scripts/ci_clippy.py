#!/usr/bin/env python3
"""Clippy over the whole workspace, the controller's tests in halves, and nothing unused passes for it (issue #759).

One clippy over all of the controller's tests held 2478 MiB of the 4096 of the `rust` job on 2026-12-25 and grows with every test. So the job
reads the tests as it builds them, one half after the other (scripts/check_test_halves.py), and the programs before both. The three runs of
`RUNS` read together what `--workspace --all-targets` reads: the workspace has no examples and no benches (scripts/test_ci_clippy.py).

Both halves are built with the helpers they share. A helper that one half alone calls is unused in the other, and that is no mistake. A
helper that no test calls is a mistake, and the compiler, which sees one half at a time, says the same words of both. So the lints of
`UNUSED` speak and do not refuse (`--force-warn`), every other lint refuses as it did (`-D warnings`), and this program refuses what they name:
- at once, where the word of one run is enough: in the programs, in the tests of another crate, under the mark of one half, and in a method of a
  trait for a type (`impl … for …`), of which a half with no use for the type says nothing. Of what a macro writes, the place is the call: one macro,
  called by both halves, writes each its own;
- else when the other half names it too, or names what it is a part of, or a thing it stands inside of. The compiler names the outermost thing
  that a half does not use and is silent about what is inside: of an enum that this half never makes it does not say which fields nobody
  reads. Inside is on the lines below the first, as `cargo fmt` writes them, or in the call of a macro that gives the thing its name.

`#[allow(dead_code)]` is not heard by these lints. The workspace has none: what nobody calls goes. Where this program is silent and the one clippy over
both halves was not, and where it is the stricter one: docs/rust-code.md, "Where the halves are not the whole".

No word is no pass: a run counts when cargo ended with 0 and its last word was that the build is finished and succeeded.

This file is the job's step, so scripts/check_ci_merge.py knows its text whole; scripts/test_ci_clippy.py holds what it does.

Run: python3 scripts/ci_clippy.py
"""
import json
import posixpath
import re
import shlex
import subprocess
import sys
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_test_halves import Halves, RustFile, Unclosed  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent


class Unused(NamedTuple):
    """A thing that nothing uses, as a lint names it. A place is (file, line, column); what a macro writes has several, its place in the text of the
    macro first, then the call of it, up to a call that no macro wrote. `parts_of`: the places of what the thing is a part of."""

    lint: str
    places: tuple
    word: str
    parts_of: tuple

    @staticmethod
    def stands(span):
        out = []
        while span:
            out.append((span["file_name"], span["line_start"], span["column_start"]))
            span = (span.get("expansion") or {}).get("span")
        return tuple(out)

    @classmethod
    def named(cls, told):
        """Every thing of one message apart: of `a` and `b` that this half does not call, the other may call one."""
        parts_of = tuple(cls.stands(span) for span in told["spans"] if not span["is_primary"])
        at = [(cls.stands(span), span["text"][0]) for span in told["spans"] if span["is_primary"]]
        if not at:
            raise ValueError(f"no place to compare: {told['rendered']}")
        return [cls(told["code"]["code"], places, text["text"][text["highlight_start"] - 1:text["highlight_end"] - 1], parts_of) for places, text in at]


class Clippy:
    """The three runs, and what of the unused things they name is refused."""

    #: (the half of the controller's tests a run reads, what cargo is told). One after the other, the programs first: two compilers of the
    #: controller at once hold more than either. The same lints in all three, or each run would read every crate anew.
    RUNS = (
        (None, ("--workspace", "--features", "admin/half_one")),
        (1, ("--workspace", "--tests", "--features", "admin/half_one")),
        (2, ("-p", "admin", "--lib", "--profile", "test", "--features", "half_two")),
    )
    UNUSED = ("dead_code", "unused_imports", "unused_macros")
    #: rustc's own count at the end of a crate. It would stand in the log with none of the warnings it counts.
    COUNT = re.compile(r"\d+ warnings? emitted")

    def __init__(self, root=ROOT, log=None):
        """`log`: where cargo's own words go (None: beside this program's)."""
        self.rust = root / "rust"
        self.halves = Halves(root)
        self.shown = set()
        self.log = log

    def read(self, words):
        """(whether cargo passed and said so, [(whether it is the controller's library, the unused thing)]) of one run. Every other word of clippy goes
        into the log, once: a program's file is read again with its tests."""
        lints = [word for lint in self.UNUSED for word in ("--force-warn", lint)]
        command = ["cargo", "clippy", "--locked", *words, "--message-format", "json", "--", "-D", "warnings", *lints]
        print("$", shlex.join(command), file=sys.stderr, flush=True)
        library, unused, finished = (self.halves.src / "lib.rs").resolve(), [], False
        with subprocess.Popen(command, cwd=self.rust, stdout=subprocess.PIPE, stderr=self.log, encoding="utf-8") as cargo:
            for said in map(json.loads, cargo.stdout):
                if said["reason"] == "build-finished":
                    finished = said["success"] is True
                if said["reason"] != "compiler-message":
                    continue
                told = said["message"]
                if (told["code"] or {}).get("code") in self.UNUSED:
                    unused.extend((Path(said["target"]["src_path"]).resolve() == library, one) for one in Unused.named(told))
                elif told["rendered"] not in self.shown and not self.COUNT.fullmatch(told["message"]):
                    self.shown.add(told["rendered"])
                    print(told["rendered"], end="", file=sys.stderr, flush=True)
        if not finished:
            print(f"clippy: cargo ended with {cargo.returncode} and did not say that the build succeeded", file=sys.stderr, flush=True)
        return cargo.returncode == 0 and finished, unused

    @staticmethod
    def rel(file):
        """A file as the halves name it, from the name the compiler gives it."""
        return posixpath.normpath(file.removeprefix("crates/admin/src/"))

    def lines(self, file):
        return self.halves.files.get(self.rel(file)) or RustFile(self.rust, file)

    def in_one_run(self, places):
        """Whether the word of one run is enough for a thing of the controller's library. It is built with one half alone, or stands in a method of a
        trait for a type: a half that has no use for the type is silent about what is in there. A file no `mod` leads to, one a build writes, is of
        both halves."""
        file, line, _ = places[-1]
        half = self.rel(file) in self.halves.built and len(self.halves.of(self.rel(file), line - 1)) == 1
        return half or any(self.lines(file).in_an_impl_for(line - 1) for file, line, _ in places)

    def on_lines_of(self, first, at):
        """Whether a place is on the lines of what begins at another, as `cargo fmt` writes it."""
        return at[0] == first[0] and first[1] <= at[1] <= self.lines(first[0]).last(first[1] - 1) + 1

    def inside(self, one, whole):
        """Whether an unused thing stands inside of another. On the lines of it: in the text that both are written in, by the same calls. Or in the call
        that gives it its name: the place of the name is all that the compiler says of it, and the rest of it is what the call writes and what the
        call is given. There a part of something is inside, and what stands in a body: a thing of its own that the call writes is beside."""
        name, *calls = whole
        if any([*one.places[step + 1:]] == calls and name[1] < at[1] and self.on_lines_of(name, at) for step, at in enumerate(one.places)):
            return True
        own = not one.parts_of and not any(self.lines(file).in_a_body(line - 1) for file, line, _ in one.places)
        return not own and any(self.on_lines_of(call, name) and any(self.on_lines_of(call, at) for at in one.places) for call in calls)

    def judged(self, runs):
        """({its places: (the thing, why it is refused)}, how many things one half alone uses), from [(the half of a run, what `read` says of it)].
        The first reason stays: the run of the first half reads the programs again, for the tests of the `tests/` folders."""
        out, shared = {}, {1: {}, 2: {}}
        for half, unused in runs:
            for library, one in unused:
                if half is None:
                    out[one.places] = one, "no program uses it; what tests alone call stands under #[cfg(test)]"
                elif not library or self.in_one_run(one.places):
                    out.setdefault(one.places, (one, "nothing uses it"))
                else:
                    shared[half][one.places] = one
        for half, other in ((1, 2), (2, 1)):
            for places, one in shared[half].items():
                if any(at in shared[other] for at in (places, *one.parts_of)) or any(self.inside(one, whole) for whole in shared[other]):
                    out.setdefault(places, (one, "nothing uses it"))
        return out, sum(places not in out for things in shared.values() for places in things)

    def run(self):
        passed, runs = True, []
        for half, words in self.RUNS:
            done, unused = self.read(words)
            passed = passed and done
            runs.append((half, unused))
        try:
            refused, shared = self.judged(runs)
        except Unclosed as unclosed:
            print(f"clippy: FAILED, {Halves.CRATE}/src/{unclosed}")
            return 1
        for places, (one, why) in sorted(refused.items()):
            (file, line, _), *calls = places
            called = f", written by the macro called at rust/{calls[-1][0]}:{calls[-1][1]}" if calls else ""
            print(f"error: rust/{file}:{line}: `{one.word}`{called}: {why} ({one.lint})")
        if refused or not passed:
            print(f"clippy: FAILED, {len(refused)} unused" + ("" if passed else ", and what clippy says above"))
            return 1
        print(f"clippy: ok. Of what both halves of the controller's tests are built with, one half alone uses {shared} things")
        return 0


if __name__ == "__main__":
    sys.exit(Clippy().run())
