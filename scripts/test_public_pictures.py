#!/usr/bin/env python3
"""A picture goes to the public mirror only when a file that goes there too shows it: the rule asked at its two doors, and the
sync's own run read (issue #539).

The text scans of the mirror cannot read a picture: `grep -I` skips it, and so does scripts/check_public_leaks.py. From
2026-12-02 to 2026-12-06 nineteen frames of mock-ups came into docs/screenshots/ with no file showing them, three of them
photographs of the live board with a machine of the fleet and its address on them, and a sync would have sent them all. #534
keeps those nineteen out by the beginnings of their names; the next frame, under a name of its own, would go out the same way.

The rule lives once, in scripts/check_public_pictures.py. Two doors lead to it: the guard, which every build runs on this tree,
and scripts/sync-public.sh, which asks it about the tree it is about to send; `--scan DIR` takes the same steps over a folder. A
sync that stopped asking, or asked about another folder, would send the picture the guard stops. So this builds a small tree for
each case and asks both doors about it: each must refuse the tree exactly when the case says so, name every picture it refuses
by its path, and name no other file of the tree.

`--scan` makes the checks of the files and nothing else. The sync's own run cannot be started here: it fetches the public copy,
commits to it, and needs it on the disk. So its text is read: the run must ask the guard about the private tree above the line
that carries the files.

This file goes to the mirror too, and a picture's path written whole in it would show that picture: a real frame there would
then go out on the strength of this test. So every picture's name here is written with its ending apart.

Negative self-test: scripts/test_guards_fail.py takes the question away from the sync's `--scan`, takes it out of the sync's run,
has the guard name no path, and has it read git's list with the Russian names in quotes; each of them must turn this red.

Run: python3 scripts/test_public_pictures.py
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GUARD = ROOT / "scripts" / "check_public_pictures.py"
SYNC = ROOT / "scripts" / "sync-public.sh"

PNG, SVG, WEBP = "png", "svg", "webp"
#: The first bytes of a PNG file: a picture holds no text, and no reader takes one for a file that could show another.
PICTURE = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x10"

BOARD = f"docs/screenshots/board.{PNG}"
ROUTING = f"docs/screenshots/routing.{PNG}"
#: Another picture under the name of a screenshot README.md shows.
PLANS_BOARD = f"docs/plans/board.{PNG}"
#: A frame under a name EXCLUDE_RE does not know: the case the review named on #539.
FRAME = f"docs/screenshots/561-panel.{PNG}"
FRAME_2 = f"docs/screenshots/561-panel-2.{PNG}"
FRAME_RU = f"docs/screenshots/кадр.{PNG}"
MOCKUP_SHOT = f"docs/mockups/561-panel.{PNG}"
GUIDE_SHOT = f"static/img/a-guide.{WEBP}"
CARD_SHOT = f"static/img/board.{WEBP}"
ICON = f"static/favicon.{SVG}"
LOGO = f"static/logo.{SVG}"
BADGE = f"static/badge.{SVG}"
#: One picture of every ending the rule calls a picture, one ending written in capitals: each name says its ending.
ENDINGS = [f"docs/shots/{ending}-shot.{ending}" for ending in
           ("png", "JPG", "jpeg", "gif", "webp", "avif", "svg", "ico", "bmp", "tif", "tiff", "heic", "heif", "jxl")]
PLAIN = "# Lama Caravan\n"

#: (a small tree: path → its text, or a picture's bytes; the pictures both doors must refuse it for; why)
CASES = [
    ({"README.md": f"![Main board]({BOARD})\n", BOARD: PICTURE}, [],
     "README shows the screenshot by its path from the root"),
    ({"docs/guide.md": f"![The routes](screenshots/routing.{PNG})\n", ROUTING: PICTURE}, [],
     "a doc shows the screenshot by its path from the doc's own folder"),
    ({"docs/sub/guide.md": f"![Main board](../screenshots/board.{PNG})\n", BOARD: PICTURE}, [],
     "a doc further down shows the screenshot by a path that climbs out of its folder"),
    ({"docs/sub/guide.md": f"![Main board](/{BOARD})\n", BOARD: PICTURE}, [],
     "a doc further down shows the screenshot by its path from the root, the way GitHub reads a link that begins with a slash"),
    ({"static/js/guide.js": f'shot: {{ file: "a-guide.{WEBP}", width: 889 }},\n', GUIDE_SHOT: PICTURE}, [],
     "a page's code names a picture under static/ bare, the way the controller serves it"),
    ({"static/index.html": f'<link rel="icon" href="/favicon.{SVG}?v=4">\n', ICON: "<svg/>\n"}, [],
     "a page shows the icon with a query after its name"),
    ({"README.md": PLAIN, FRAME: PICTURE}, [FRAME],
     "a new frame under a name EXCLUDE_RE does not know, and no file shows it"),
    ({"README.md": PLAIN, FRAME: PICTURE, FRAME_2: PICTURE}, [FRAME, FRAME_2],
     "two such frames, and each one is named"),
    ({"README.md": PLAIN, "scripts/frames.py": f'FRAME = "561-panel.{PNG}"\n', FRAME: PICTURE}, [FRAME],
     "a script names the frame bare: outside static/ a name is not a path, and no file shows the frame"),
    ({"README.md": f"![Main board]({BOARD})\n", BOARD: PICTURE, PLANS_BOARD: PICTURE}, [PLANS_BOARD],
     "README shows one picture of a name, and no file shows the other picture of that name"),
    ({"README.md": PLAIN, "changelog.d/2026-12-07-panel.md": f"- The frame `{FRAME}` shows the new panel.\n", FRAME: PICTURE},
     [FRAME], "a changelog line names the frame by its path, and no file shows it"),
    ({"CHANGELOG.md": f"## 2.2.0\n\n- The frame `{FRAME}` shows the new panel.\n", FRAME: PICTURE}, [FRAME],
     "the changelog names the frame by its path, and no file shows it"),
    ({"README.md": PLAIN, "docs/mockups/561-panel.html": f'<img src="../screenshots/561-panel.{PNG}">\n', FRAME: PICTURE},
     [FRAME], "only a page the sync leaves out shows the frame"),
    ({"README.md": PLAIN, MOCKUP_SHOT: PICTURE}, [],
     "a picture EXCLUDE_RE leaves out does not go out, so nothing has to show it"),
    ({"docs/screenshots/README.md": f"![Old](old-board.{PNG}) ![Dashboard](dashboard.{PNG})\n", BOARD: PICTURE}, [BOARD],
     "a file in the screenshot's folder names longer names that end in its name, after a hyphen or a letter"),
    ({"static/js/cards.js": f'["old-board.{WEBP}", "dashboard.{WEBP}"]\n', CARD_SHOT: PICTURE}, [CARD_SHOT],
     "a page names longer names that end in the name of a picture under static/, after a hyphen or a letter"),
    ({"README.md": PLAIN, LOGO: f'<svg><image href="badge.{SVG}"/></svg>\n', BADGE: f'<svg><image href="logo.{SVG}"/></svg>\n'},
     [LOGO, BADGE], "two drawings name each other, and no file that is not a picture shows either of them"),
    ({"README.md": PLAIN, **{shot: PICTURE for shot in ENDINGS}}, ENDINGS,
     "a picture of every ending the rule knows, one ending in capitals, and no file shows them"),
]

#: Trees with a git of their own, whose list of names the guard reads then: git writes a Russian one in quotes and by the numbers of its bytes,
#: unless it is asked for names as they are, and a name in quotes ends in no picture's ending.
IN_GIT = [
    ({"README.md": PLAIN, FRAME_RU: PICTURE}, [FRAME_RU], "a new frame with a Russian name in a tree of git's, and no file shows it"),
]

#: The line by which the sync's own run asks the guard about the private tree, and the beginning of the line that carries the files.
ASKED, CARRIES = 'pictures "$PRIV"', "rsync "


class Doors:
    """The same small tree, asked of the guard and of the sync."""

    def __init__(self):
        self.doors = {"the guard": [sys.executable, str(GUARD)], "the sync": ["bash", str(SYNC), "--scan"]}

    @staticmethod
    def built(tree, folder):
        for rel, body in tree.items():
            path = folder / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            if isinstance(body, bytes):
                path.write_bytes(body)
            else:
                path.write_text(body, encoding="utf-8")

    @classmethod
    def asked(cls, tree, doors, in_git=False):
        """What each door answered about the tree: its exit code and its words."""
        # Not the GIT_DIR of whoever runs this: `git init` would go there.
        env = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        with tempfile.TemporaryDirectory(prefix="caravan-mirror-pictures-") as tmp:
            cls.built(tree, Path(tmp))
            if in_git:
                subprocess.run(["git", "init", "-q", tmp], check=True, env=env)
            said = {door: subprocess.run([*command, tmp], capture_output=True, text=True, env=env) for door, command in doors.items()}
        return {door: (run.returncode, run.stdout + run.stderr) for door, run in said.items()}

    def problems(self):
        """Every door that let a tree go when it had to stop it, stopped it when it had to let it go, or named the wrong files."""
        bad, doors = [], dict(self.doors)
        if not GUARD.is_file():
            # Said, and the sync is still asked: a door with no rule behind it is the first thing to know, not the only one.
            bad.append(f"{GUARD.relative_to(ROOT)} is not there: the rule has no reader")
            del doors["the guard"]
        for tree, refused, why in CASES + IN_GIT:
            for door, (code, words) in self.asked(tree, doors, in_git=(tree, refused, why) in IN_GIT).items():
                if refused and code == 0:
                    bad.append(f"{door} lets {', '.join(refused)} go out ({why}), and no file that goes out shows it")
                    continue
                if not refused and code != 0:
                    bad.append(f"{door} stops a tree it has to let go ({why}): {' '.join(words.split())[-300:]}")
                    continue
                bad += [f"{door} stops the tree ({why}) and does not name {path}" for path in refused if path not in words]
                bad += [f"{door} names {path} ({why}), and that file is not one to stop"
                        for path in tree if path not in refused and path in words]
        return bad


class SyncRun:
    """The sync's own run, read: it must ask the guard about the private tree above the line that carries the files."""

    def __init__(self, text):
        self.lines = text.splitlines()

    def problems(self):
        asked = [number for number, line in enumerate(self.lines, 1) if line == ASKED]
        carries = [number for number, line in enumerate(self.lines, 1) if line.startswith(CARRIES)]
        if not carries:
            return [f"{SYNC.relative_to(ROOT)} has no line that begins with `{CARRIES}`: this test no longer knows where its run "
                    "carries the files"]
        if not asked or asked[0] > carries[0]:
            return [f"{SYNC.relative_to(ROOT)} carries the files at line {carries[0]}, and its run does not ask the guard about "
                    f"the private tree above it: no line `{ASKED}` there"]
        return []


def main():
    bad = Doors().problems() + SyncRun(SYNC.read_text(encoding="utf-8")).problems()
    if bad:
        print("public pictures: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        print("  one rule, two doors: scripts/check_public_pictures.py, and scripts/sync-public.sh, which asks it", file=sys.stderr)
        return 1
    stopped = sum(1 for _, refused, _ in CASES + IN_GIT if refused)
    print(f"public pictures OK: {len(CASES + IN_GIT)} trees, {stopped} of them stopped; the guard and the sync answer each of them alike, "
          "and the sync's run asks the guard before it carries a file")
    return 0


if __name__ == "__main__":
    sys.exit(main())
