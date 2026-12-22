#!/usr/bin/env python3
"""A picture goes to the public mirror only when a file that goes there too shows it (issue #539).

The mirror's scans read text: scripts/sync-public.sh greps with `-I`, which skips a picture, and scripts/check_public_leaks.py
skips what does not read as text. So a picture went out unread. From 2026-12-02 to 2026-12-06 nineteen frames of mock-ups came
into docs/screenshots/, in Russian, three of them photographs of the live board with a machine of the fleet and its address on
them, and no file showed any of them. #534 keeps those nineteen out by the beginnings of their names; a frame under a new name
would go out the same way. What has to go out is what the public project shows: the screenshots README.md shows, the board's
icon.

So a picture the sync would carry must be shown by another file the sync carries, one that reads as text: that file holds the
picture's path, from the root or from the file's own folder, the way a link or an `<img>` names it. A picture under static/ is
shown by its bare name too: the controller serves that folder, and its pages name a picture there bare (`/favicon.svg`; the
pictures of the guides of /engines, `/img/{file}`, went in #715). Anywhere else a bare name shows nothing: a script or a note
may name a frame without showing it, and two pictures of one name in two folders are two pictures. A file the sync leaves out
shows nothing to the mirror. Neither does the changelog: it names what a change brought, the frames of a mock-up task among
them, and it keeps every name it was ever given. Nor does a picture: a drawing may name another, and two drawings that name
each other would carry each other out.

A picture is a file whose name ends in one of PICTURE's endings, in capitals or not.

This is the rule's one reader. scripts/sync-public.sh asks it about the tree it is about to send and stops on its no, before a
file is carried. scripts/test_public_pictures.py asks both doors, this guard and the sync's `--scan`, about the same small trees.

Run: python3 scripts/check_public_pictures.py [folder]     (this tree unless a folder is named)
"""
import posixpath
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_public_leaks import ROOT, SYNC, MirrorRules, public_files  # noqa: E402  (the files a sync carries, chosen once)

#: What the rule calls a picture: the endings a screenshot, a photograph, a frame, a drawing or an icon is saved with.
PICTURE = re.compile(r"\.(png|jpe?g|gif|webp|avif|svg|ico|bmp|tiff?|heic|heif|jxl)$", re.IGNORECASE)
#: The changelog names pictures and shows none.
CHANGELOG = re.compile(r"^(CHANGELOG\.md|changelog\.d/)")
#: The folder the controller serves: its pages name a picture there by its bare name.
SERVED = "static/"


class Picture:
    """A picture the sync would carry, and the words a file shows it by."""

    def __init__(self, rel):
        self.rel = rel
        self.name = posixpath.basename(rel)

    def shown_by(self, rel, text):
        """Whether the text of the file at `rel` shows this picture: it holds the picture's path from the root or from the file's
        own folder, or, for a picture under static/, its bare name. A word counts whole: no letter, digit, `_` or `-` right
        before it, so a longer name that ends in it (old-board, dashboard) shows nothing, while a slash, a quote or a bracket
        before it, and a query after it (`?v=4`), leave it whole."""
        if self.name not in text:
            return False
        words = {self.rel, posixpath.relpath(self.rel, posixpath.dirname(rel) or ".")}
        if self.rel.startswith(SERVED):
            words.add(self.name)
        return any(re.search(r"(?<![\w-])" + re.escape(word), text) for word in words)


class MirrorPictures:
    """The pictures a sync would carry from a folder, and those of them that no other file it carries shows."""

    def __init__(self, root):
        self.root = root
        self.files = public_files(MirrorRules(SYNC.read_text(encoding="utf-8")), root)
        self.pictures = [rel for rel in self.files if PICTURE.search(rel)]

    def texts(self):
        """The files that may show a picture, each with its text: every file the sync carries that reads as text, but the
        changelog and the pictures themselves. The sync script is not among the files: public_files leaves it out, for its
        lines name what the sync keeps private."""
        for rel in self.files:
            if CHANGELOG.match(rel) or PICTURE.search(rel):
                continue
            try:
                yield rel, (self.root / rel).read_text(encoding="utf-8")
            except (UnicodeDecodeError, OSError):
                continue

    def unshown(self):
        """The pictures that no file of texts() shows, in the order the sync lists them."""
        waiting = [Picture(rel) for rel in self.pictures]
        for rel, text in self.texts():
            if not waiting:
                break
            waiting = [picture for picture in waiting if not picture.shown_by(rel, text)]
        return [picture.rel for picture in waiting]


def main(argv):
    root = Path(argv[1]).resolve() if len(argv) > 1 else ROOT
    if not root.is_dir():
        # A folder that is not there has no pictures, and "none" would read as "none unshown".
        print(f"check_public_pictures: FAILED — no folder {argv[1]}")
        return 1
    mirror = MirrorPictures(root)
    unshown = mirror.unshown()
    if unshown:
        print(f"check_public_pictures: FAILED — {len(unshown)} picture(s) the public mirror would carry, "
              "and no file it carries shows them:")
        for rel in unshown:
            print(f"  - {rel}")
        print("  a picture goes out only when a file that goes out too holds its path, from the root or from that file's folder, "
              "or, under static/, its bare name; the changelog and the pictures show nothing. Show it where it belongs, keep it "
              "private in EXCLUDE_RE of scripts/sync-public.sh, or remove it if nothing shows it")
        return 1
    print(f"check_public_pictures OK: {len(mirror.pictures)} pictures the mirror would carry, each shown by a file it carries")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
