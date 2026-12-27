#!/usr/bin/env python3
"""The words on the pictures the public mirror would carry: the rule of the text, and no Russian line (issue #657, step 1).

The mirror's scans read text and skip a picture (`grep -I`, and scripts/check_public_leaks.py skips what does not read as text).
On 2026-12-06 a helper read 31 pictures by hand: three photographs of the live board carried the GPU machine's name and a home
address, nineteen frames were in Russian. The owner, the same day: «и чтобы скрины интерфейса на EN были а не на ру».

So each picture the sync would carry is read, and each line read on it is held to:
- the rule of the text, LEAK_RE and FLEET_RE with their exemptions of scripts/sync-public.sh, read through
  check_public_leaks.MirrorRules — one rule in one place, the picture's path standing where a file's path stands;
- no Russian line: three Russian letters in a row. Recognition sees letters, not a language, so two letters (an «Ок» read off an
  icon) are not a line.
The pictures are the ones check_public_pictures.py counts as pictures, among the files the sync carries (public_files). A raster
picture is read by macOS Vision (scripts/picture_text.swift); an SVG is text, and its own lines are read.

Not read is not clean. A picture the reader cannot open stops the sync by its path; a machine with no reader — Vision is on macOS
only — stops it too and says the pictures were not checked. The sync runs on a Mac.

Why this is not a check_*.py: the `checks` job of CI runs every check_*.py on Linux, where no picture can be read, so there it
could only stop or skip every build. It is the sync's tool; scripts/test_public_picture_text.py holds its rule on every machine
with a stand-in reader, and the real reader where there is one.

Run: python3 scripts/public_picture_text.py [folder]     (this tree unless a folder is named)
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_public_leaks import ROOT, SYNC, MirrorRules, public_files  # noqa: E402  (the rule and the files, kept once)
from check_public_pictures import PICTURE  # noqa: E402  (what a picture is, kept once)

SWIFT = ROOT / "scripts" / "picture_text.swift"
#: A Russian line: three Russian letters in a row.
RUSSIAN = re.compile(r"[А-Яа-яЁё]{3,}")


class Unread:
    """A picture the reader could not read, and why: a state of its own, never an empty list of lines."""

    def __init__(self, why):
        self.why = why


class Vision:
    """macOS Vision through `swift`: every picture of a run in one start, for each start compiles the script anew."""

    ABSENT = "no macOS Vision here: the words on the pictures are read only on a Mac, by swift"

    def available(self):
        return sys.platform == "darwin" and shutil.which("swift") is not None

    @staticmethod
    def run(*words, cwd=None):
        """One start of `swift` on the script. Each start leaves a folder where TMPDIR points and never takes it away (issue #710):
        it gets a folder of its own, gone with the run."""
        with tempfile.TemporaryDirectory(prefix="caravan-picture-swift-") as own:
            return subprocess.run(["swift", str(SWIFT), *words], cwd=cwd, capture_output=True, text=True,
                                  env={**os.environ, "TMPDIR": own})

    def read(self, root, rels):
        run = self.run("read", *rels, cwd=root)
        said = {rel: [] for rel in rels}
        if run.returncode != 0:
            return {rel: Unread(f"swift ended with {run.returncode}: {run.stderr.strip()[-200:]}") for rel in rels}
        for line in run.stdout.splitlines():
            rel, _, words = line.partition("\t")
            if rel not in said or isinstance(said[rel], Unread):
                continue
            if words.startswith("!unread "):
                said[rel] = Unread(words[len("!unread "):])
            else:
                said[rel].append(words)
        return said


class PictureText:
    """The pictures of a folder that the sync would carry, and what their words say against the rule."""

    def __init__(self, root, reader):
        self.root, self.reader = root, reader
        self.rules = MirrorRules(SYNC.read_text(encoding="utf-8"))
        self.pictures = [rel for rel in public_files(self.rules, root) if PICTURE.search(rel)]

    def lines(self):
        """Each picture's lines: an SVG's own, the others' as the reader reads them. None when a picture needs a reader and
        there is none."""
        drawn = [rel for rel in self.pictures if not rel.lower().endswith(".svg")]
        said = {}
        for rel in self.pictures:
            if rel not in drawn:
                said[rel] = (self.root / rel).read_text(encoding="utf-8", errors="replace").split("\n")
        if drawn:
            if not self.reader.available():
                return None
            said.update(self.reader.read(self.root, drawn))
        return said

    def refusals(self):
        """Every reason the sync must stop, a picture's path and its line in each; nothing when every picture reads clean."""
        said = self.lines()
        if said is None:
            return [f"картинки не проверены: {len(self.pictures)} шт., распознавания на этой машине нет ({Vision.ABSENT})"]
        bad = []
        for rel in self.pictures:
            lines = said.get(rel, Unread("the reader did not answer about it"))
            if isinstance(lines, Unread):
                bad.append(f"{rel}: картинка не прочитана — {lines.why}")
                continue
            for number, line in enumerate(lines, 1):
                if self.rules.hits(rel, number, line):
                    bad.append(f"{rel}:{number}: имя или адрес — {self.rules.shown(line)}")
                elif RUSSIAN.search(line):
                    bad.append(f"{rel}:{number}: русская строка — {line.strip()[:110]}")
        return bad


def main(argv):
    root = Path(argv[1]).resolve() if len(argv) > 1 else ROOT
    if not root.is_dir():
        print(f"public picture text: FAILED — no folder {argv[1]}")
        return 1
    check = PictureText(root, Vision())
    bad = check.refusals()
    if bad:
        print(f"public picture text: FAILED — {len(bad)} line(s) on the pictures the public mirror would carry:")
        for line in bad[:40]:
            print(f"  - {line}")
        print("  a picture goes out in English and with no machine's name or address on it: take the shot again on the stand, "
              "or keep it private in EXCLUDE_RE of scripts/sync-public.sh")
        return 1
    print(f"public picture text OK: {len(check.pictures)} pictures the mirror would carry, read, none with a private name or a "
          "Russian line")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
