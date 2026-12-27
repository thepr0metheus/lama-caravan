#!/usr/bin/env python3
"""The words on the pictures the public mirror carries: the rule of the text, and English only (issue #657, step 1).

The mirror's scans read text, and a picture holds none they can read: on 2026-12-06 a helper read 31 pictures by hand and found
three photographs of the live board with the GPU machine's name and a home address on them, and nineteen frames in Russian.
scripts/public_picture_text.py reads the words on each picture the sync would carry (macOS Vision, scripts/picture_text.swift)
and holds every line to the rule of the text, LEAK_RE and FLEET_RE of scripts/sync-public.sh, and to one more: no Russian line,
that is no three Russian letters in a row. A picture it could not read, and a machine with no reader at all, are a refusal too:
"not read" must never pass as "nothing found".

This asks the check four ways:
- with a stand-in reader that answers given lines: the rule itself, on every machine, CI's Linux too;
- with the real reader on pictures drawn here: on macOS only, for Vision is there only. Elsewhere this half is SKIPPED and its
  last line says so and why: a skip read as a pass is what #370 cost;
- with a stand-in `swift`: a start works in a temporary folder of its own and takes the folder away (issue #710). It is asked
  first: when it fails, the real reader is not started, for each start would leave a folder on the machine;
- the sync's own run, read: it must ask the check about the private tree above the line that carries the files.

This file goes to the mirror too: the names the rule stops are written in halves, and a picture's path is written with its
ending apart.

Negative self-test: scripts/test_guards_fail.py takes the question out of the sync's run, takes the Russian rule out of the check,
has the check pass a picture it could not read, and starts `swift` with no folder of its own; each must turn this red.

Run: python3 scripts/test_public_picture_text.py
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import public_picture_text  # noqa: E402
from public_picture_text import PictureText, Unread, Vision  # noqa: E402

SYNC = ROOT / "scripts" / "sync-public.sh"
CHECK = ROOT / "scripts" / "public_picture_text.py"

GPU_MACHINE = "Sky" + "net"
MACHINE = "at" + "las"
NET = "192." + "168.30.20"
PNG = "png"
SHOT = f"docs/screenshots/board.{PNG}"
GUIDE = f"static/img/a-guide.{PNG}"
HIDDEN = f"docs/mockups/561-panel.{PNG}"  # EXCLUDE_RE keeps docs/mockups/ private: the check does not read it


class StandIn:
    """A reader that answers given lines, or cannot read a picture, or is not there at all."""

    def __init__(self, lines, unreadable=(), here=True):
        self.lines, self.unreadable, self.here = lines, set(unreadable), here
        self.asked = []

    def available(self):
        return self.here

    def read(self, root, rels):
        self.asked += list(rels)
        return {rel: Unread("the stand-in cannot read it") if rel in self.unreadable else list(self.lines.get(rel, []))
                for rel in rels}


#: (the lines on each picture, the pictures the reader cannot read, whether a reader is there, the pictures the check must stop
#: and the words its refusal must carry, why)
CASES = [
    ({SHOT: ["MAIN BOARD", "sierra-pc", "GPU 0 RTX 3090"]}, (), True, {}, "an English board with a neutral machine"),
    ({SHOT: [f"• {GPU_MACHINE}-pc"]}, (), True, {SHOT: f"{GPU_MACHINE}-pc"}, "the GPU machine's name on a board"),
    ({SHOT: [f"The scout runs on {MACHINE}."]}, (), True, {SHOT: MACHINE}, "another machine's name"),
    ({GUIDE: [f"caravan at {NET}:23999"]}, (), True, {GUIDE: NET}, "an address of the home network"),
    ({SHOT: ["Сборки машины"]}, (), True, {SHOT: "Сборки"}, "a Russian line"),
    ({SHOT: ["GPU 0 • Ок"]}, (), True, {}, "two Russian letters are not a Russian line: recognition sees letters, not language"),
    ({SHOT: ["MAIN BOARD"], GUIDE: []}, (GUIDE,), True, {GUIDE: "не прочитана"}, "a picture the reader cannot read"),
    ({SHOT: ["MAIN BOARD"]}, (), False, {"": "не проверены"}, "no reader on the machine"),
    ({SHOT: ["MAIN BOARD"], HIDDEN: [f"{GPU_MACHINE}-pc"]}, (), True, {}, "a picture the sync keeps private is not read"),
]


class Tree:
    """A small tree of pictures, as the sync would see it: each picture and one README that shows it."""

    @staticmethod
    def built(folder, pictures):
        for rel in pictures:
            path = folder / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            if not path.exists():
                path.write_bytes(b"\x89PNG\r\n\x1a\n")
        (folder / "README.md").write_text("".join(f"![shot]({rel})\n" for rel in pictures), encoding="utf-8")


class RuleCases:
    """The check with a stand-in reader: what it stops, and that it names each picture and line."""

    def problems(self):
        bad = []
        for lines, unreadable, here, stops, why in CASES:
            with tempfile.TemporaryDirectory(prefix="caravan-picture-text-") as tmp:
                Tree.built(Path(tmp), lines)
                reader = StandIn(lines, unreadable, here)
                check = PictureText(Path(tmp), reader)
                said = check.refusals()
            words = "\n".join(said)
            if stops and not said:
                bad.append(f"«{why}»: the check lets it go")
            if not stops and said:
                bad.append(f"«{why}»: the check stops it: {words}")
            for rel, word in stops.items():
                if rel and rel not in words:
                    bad.append(f"«{why}»: the refusal does not name {rel}")
                if word not in words:
                    bad.append(f"«{why}»: the refusal does not say «{word}»")
            if HIDDEN in reader.asked:
                bad.append(f"«{why}»: the check read {HIDDEN}, a picture the sync keeps private")
        return bad


class VisionCases:
    """The real reader on pictures drawn here: macOS only. Elsewhere the reason it was not asked."""

    #: (the words drawn on a picture, whether the check must stop it)
    DRAWN = [("Lama Caravan main board", False), (f"The scout runs on {GPU_MACHINE.lower()}-pc", True),
             ("Сборки машины", True)]

    def __init__(self):
        self.skipped = "" if Vision().available() else Vision.ABSENT

    def problems(self):
        if self.skipped:
            return []
        bad = []
        for words, stops in self.DRAWN:
            with tempfile.TemporaryDirectory(prefix="caravan-picture-vision-") as tmp:
                folder = Path(tmp)
                Tree.built(folder, [SHOT])
                drawn = Vision.run("draw", str(folder / SHOT), words)
                if drawn.returncode != 0:
                    bad.append(f"«{words}» was not drawn: {drawn.stderr.strip()[-300:]}")
                    continue
                run = subprocess.run([sys.executable, str(CHECK), tmp], capture_output=True, text=True)
            if stops and (run.returncode == 0 or SHOT not in run.stdout + run.stderr):
                bad.append(f"«{words}» on a picture: the check does not stop it by name: {run.stdout + run.stderr}")
            if not stops and run.returncode != 0:
                bad.append(f"«{words}» on a picture: the check stops it: {run.stdout + run.stderr}")
        return bad


class OwnFolder:
    """The reader leaves nothing in the temporary folder it was started under: a stand-in `swift` that leaves a folder there."""

    def problems(self):
        with tempfile.TemporaryDirectory(prefix="caravan-picture-own-") as tmp:
            programs, folder = Path(tmp) / "bin", Path(tmp) / "tmp"
            programs.mkdir()
            folder.mkdir()
            swift = programs / "swift"
            swift.write_text('#!/bin/sh\nmkdir "$TMPDIR/TemporaryDirectory.$$"\nprintf "%s\\tMAIN BOARD\\n" "$3"\n', encoding="utf-8")
            swift.chmod(0o755)
            before, kept = dict(os.environ), tempfile.tempdir
            os.environ.update(PATH=f"{programs}{os.pathsep}{before['PATH']}", TMPDIR=str(folder))
            tempfile.tempdir = None
            try:
                said = Vision().read(Path(tmp), [SHOT])
            finally:
                os.environ.clear()
                os.environ.update(before)
                tempfile.tempdir = kept
            left = sorted(path.name for path in folder.iterdir())
        bad = [] if said == {SHOT: ["MAIN BOARD"]} else [f"the stand-in swift was not read: {said}"]
        return bad + ([f"the reader left {left} in the temporary folder"] if left else [])


class SyncRun:
    """The sync's own run, read: it asks the check about the private tree above the line that carries the files."""

    ASKED, CARRIES = 'picture_text "$PRIV"', "rsync "

    def problems(self):
        lines = SYNC.read_text(encoding="utf-8").splitlines()
        asked = [number for number, line in enumerate(lines, 1) if line == self.ASKED]
        carries = [number for number, line in enumerate(lines, 1) if line.startswith(self.CARRIES)]
        if not carries:
            return [f"{SYNC.relative_to(ROOT)} has no line that begins with `{self.CARRIES}`"]
        if not asked or asked[0] > carries[0]:
            return [f"{SYNC.relative_to(ROOT)} carries the files at line {carries[0]} without asking the check about the words "
                    f"on the pictures above it: no line `{self.ASKED}` there"]
        if "public_picture_text.py" not in SYNC.read_text(encoding="utf-8"):
            return [f"{SYNC.relative_to(ROOT)} does not call scripts/public_picture_text.py"]
        return []


def main():
    vision = VisionCases()
    bad = OwnFolder().problems() or RuleCases().problems() + vision.problems() + SyncRun().problems()
    if bad:
        print("public picture text: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        return 1
    real = f"SKIPPED the real reader — {vision.skipped}" if vision.skipped else f"{len(VisionCases.DRAWN)} drawn pictures read by Vision"
    print(f"public picture text OK: {len(CASES)} cases by a stand-in reader, the sync asks before it carries a file; {real}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
