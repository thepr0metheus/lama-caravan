#!/usr/bin/env python3
"""What the public mirror carries, file by file, asked of the sync's own rule (issue #534).

scripts/sync-public.sh carries `git ls-files` minus EXCLUDE_RE to the public copy. What stays out lives there, once:
this test reads EXCLUDE_RE out of the script through check_public_leaks.MirrorRules, the reader the leak guard uses,
and takes git's list of files as the sync does. The command by which the sync applies the rule is not asked here:
scripts/test_public_copy_guards.py runs the sync itself, and holds the files it puts into the copy to this reading of the
rule, by Python's `re` where the sync reads it with `grep -E` (issue #711).

CASES are the owner's answers of 2026-12-06 (epic #533) written as files. The pages of mock-ups, the frames of
mock-ups in Russian (three of them are photographs of the live board, with a machine of the fleet and its address on
them) and the nine working plans stay private. The four screenshots README.md shows and the six pictures of the
/engines windows go out, as they did. So do README.md and the public docs whose names begin as a private plan's do: a line of
EXCLUDE_RE cut short would take them along. A wrong line in EXCLUDE_RE is paid on GitHub: a private file, once pushed,
stays in the history of every clone and fork, and a public file left out breaks the page that shows it.

A case whose file has left the tree checks nothing: a private file that moved would go out under its new name while
its case stayed quiet. So a missing file is red too, in the private tree. The public copy holds none of the files the
rule leaves out, by design: there a file the rule leaves out is red by its own name, and of the cases only the files
that go out are asked. AGENTS.md tells the two trees apart: it is never mirrored.

Negative self-test: scripts/test_guards_fail.py empties EXCLUDE_RE, has it leave out nothing, and takes single lines out of
it; each must turn this red.

Run: python3 scripts/test_public_mirror_files.py
"""
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check_public_leaks import SKIP_DIRS, MirrorRules, SYNC  # noqa: E402  (what stays out lives in the sync script, once)

ROOT = Path(__file__).resolve().parents[1]
#: Where the private list of words lies: the sync script names it, once (issue #658).
PRIVATE_LIST = MirrorRules(SYNC.read_text(encoding="utf-8")).private_list

#: The screenshots README.md shows. The fifth of 2.0.0, of the cell window that left README with the window itself on
#: 2026-11-10, left the tree when no file showed it any more (issue #539).
README_SHOTS = ("board", "hf", "machine", "routing")
#: The public docs beside the private plans: each begins as a plan does (docs/basalt-security-…, docs/cell-workspace-…,
#: docs/engine-catalog-…).
PLAN_NEIGHBOURS = ("docs/basalt.md", "docs/cell-health.md", "docs/engine-packages.md")
MOCKUP_PAGES = ("453-on-demand-groups", "491-machine-edge-tabs", "499-engines-usability", "504-parts-placement")
FRAMES = (
    "499-before-after", "499-mockups",
    "504-parts-0-now", "504-parts-3a-1-carry", "504-parts-3a-2-drop", "504-parts-3b-1-carry", "504-parts-3b-2-drop",
    "504-parts-4a-lane", "504-parts-4b-1-row", "504-parts-4b-2-row-stopped",
    "on-demand-groups-0-now", "on-demand-groups-1-groups", "on-demand-groups-2-transfer", "on-demand-groups-3-switch",
    "on-demand-groups-4-refuse", "on-demand-groups-labels",
    "on-demand-live-1-machine", "on-demand-live-2-group-menu", "on-demand-live-3-card-lanes",
)
#: The acceptance's frames of a block of /engines (#722): drawn in a browser from written-out answers, in Russian,
#: shown by no public file — the same door the mock-up frames go out by.
ACCEPTANCE = ("722-endings-words", "722-endings-refused", "722-endings-empty", "722-endings-viewer", "722-endings-retry")
PLANS = (
    "docs/cell-workspace-plan.md", "docs/engine-catalog-plan.md", "docs/next-fixes-2026-11-11.md",
    "docs/basalt-security-2026-11-11.md", "docs/voice-acceptance.md", "docs/model-defaults-audit.md",
    "docs/superpowers/plans/2026-12-03-on-demand-all-loaded.md",
    "docs/superpowers/specs/2026-12-02-agent-engine-answers-design.md",
    "docs/superpowers/specs/2026-12-03-on-demand-all-loaded-design.md",
)

#: (a file of the tree, whether the mirror carries it, why)
CASES = [
    *[(f"docs/screenshots/{name}.png", True, "a screenshot README.md shows, in English") for name in README_SHOTS],
    ("README.md", True, "the front page of the public project"),
    *[(path, True, "a public doc beside a private plan") for path in PLAN_NEIGHBOURS],
    *[(f"docs/mockups/{name}.html", False, "a page of mock-ups, in Russian") for name in MOCKUP_PAGES],
    *[(f"docs/screenshots/{name}.png", False, "a frame of mock-ups, in Russian") for name in FRAMES],
    *[(f"docs/screenshots/{name}.png", False, "a frame of an acceptance, in Russian") for name in ACCEPTANCE],
    *[(path, False, "a working plan") for path in PLANS],
    ("docs/progress/params-page-649.md", False, "the course of an issue's work, in Russian"),
    # The words the copy must not carry, the names of the agents and of their machine among them: the list cannot go out
    # with them (issue #658). A sync without it refuses, so the private tree must hold it.
    (PRIVATE_LIST, False, "the private list of words the copy must not carry"),
]

#: (a name, whether the mirror carries it, why), asked of EXCLUDE_RE alone: no such file need stand in the tree. A desk's notes
#: on the steps of an issue, `PROGRESS-<issue>.md`, live in its branch and leave before the merge; PROGRESS-651.md was merged
#: and stood in the set of 2.2.0 (issue #658). The rule takes them at any depth, so the next one forgotten stays out too.
NAMES = [
    ("PROGRESS-651.md", False, "a desk's notes on the steps of an issue"),
    ("docs/PROGRESS-709.md", False, "a desk's notes on the steps of an issue, in a folder"),
    ("docs/progress/next-issue-700.md", False, "the course of an issue's work: docs/progress/ holds them (issue #658)"),
    ("docs/public-records/next-change.md", False, "the words a change goes to GitHub with: there they are its commit (issue #791)"),
    ("docs/progress.md", True, "a doc whose name only begins like the notes"),
    ("PROGRESS-651.txt", True, "not a page of notes"),
    # Asked of the rule alone too: the public copy has no such file, and its case above asks nothing there (issue #658).
    (PRIVATE_LIST, False, "the private list of words the copy must not carry"),
]


class MirrorFiles:
    """The files a sync would carry: git's list of the tree minus EXCLUDE_RE, read out of the sync script."""

    def __init__(self):
        rules = MirrorRules(SYNC.read_text(encoding="utf-8"))
        self.exclude = rules.exclude
        self.tracked = self.listed()
        self.carried = {path for path in self.tracked if not rules.exclude.search(path)}
        # The first path of EXCLUDE_RE: it stands in the private tree, and a sync never carries it.
        self.private_tree = "AGENTS.md" in self.tracked

    @staticmethod
    def listed():
        """git's list of the tree; in a copy without git, as scripts/test_guards_fail.py makes, every file of it, as
        check_public_leaks.public_files reads such a copy."""
        if (ROOT / ".git").exists():
            listed = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, text=True, check=True)
            return {name for name in listed.stdout.split("\0") if name}
        return {str(p.relative_to(ROOT)) for p in ROOT.rglob("*")
                if p.is_file() and not SKIP_DIRS.intersection(p.relative_to(ROOT).parts)}

    def problems(self):
        """Every case the rule answers wrong, every case whose file is not there to ask about, and in the public copy
        every file the rule leaves out."""
        bad = []
        if not self.private_tree:
            bad += [f"{path} is in the public copy, and EXCLUDE_RE leaves it out"
                    for path in sorted(self.tracked - self.carried)]
        for path, carried, why in CASES:
            if path not in self.tracked:
                if carried or self.private_tree:
                    follow = "its case here" if carried else "its case here and its line in EXCLUDE_RE"
                    bad.append(f"{path} ({why}) is not in the tree: the case checks nothing. If the file moved, "
                               f"move {follow}")
            elif path in self.carried and not carried:
                bad.append(f"{path} ({why}) goes out to the mirror: EXCLUDE_RE does not leave it out")
            elif path not in self.carried and carried:
                bad.append(f"{path} ({why}) stays out of the mirror: EXCLUDE_RE leaves it out, and it must go out")
        bad += [f"{name} ({why}) " + ("stays out of the mirror: EXCLUDE_RE leaves it out, and it must go out" if carried
                                     else "would go out to the mirror: EXCLUDE_RE does not leave it out")
                for name, carried, why in NAMES if bool(self.exclude.search(name)) == carried]
        return bad + self.named_private()

    def named_private(self):
        """README.md is the public project's first page: a file it names and the sync leaves out sends its reader after a file
        the public copy does not have (issue #657: `deploy/nas/release_ship.py` in the row «Scout hosts»). Only in the private
        tree, the one that holds the files the rule leaves out."""
        if not self.private_tree:
            return []
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        return [f"README.md names {path}, and EXCLUDE_RE keeps it out of the public copy"
                for path in sorted(self.tracked - self.carried) if path in readme]


def main():
    files = MirrorFiles()
    bad = files.problems()
    if bad:
        print("public mirror files: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        print("  what stays out of the public copy is EXCLUDE_RE in scripts/sync-public.sh", file=sys.stderr)
        return 1
    going = sum(1 for _, carried, _ in CASES if carried)
    print(f"public mirror files OK: {going} cases go out, {len(CASES) - going} stay out; "
          f"a sync would carry {len(files.carried)} of {len(files.tracked)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
