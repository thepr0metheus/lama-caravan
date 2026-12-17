#!/usr/bin/env python3
"""The guards and tests the sync runs on the public tree, run here on the files of the copy (issue #657, step 4).

scripts/sync-public.sh runs test_guards_fail, test_cell_servers and a list of guards on the public copy, and stops the release on
the first no. CI ran them on the private tree only, which holds the files EXCLUDE_RE keeps private. A breakage that leans on such a
file passes there and fails on the copy: the first self-test of check_public_pictures did (#539), and it would have been seen on
the day of the release. So this asks the sync itself for those checks, `--public-checks DIR`: the sync takes the files it carries
(git's list minus EXCLUDE_RE), puts them in DIR, and runs on them the same checks its release runs on the copy. Neither the files
nor the list of checks is written twice.

The folder is made here, empty, and removed after. The mode writes nothing outside it, pushes nothing and makes no release.

In a tree with no sync script, or with no git, there is no copy to make: this says so in its last line and passes. Its last line
says how many checks ran, how many were skipped and why, as test_guards_fail says it: a skip unsaid reads as a pass.

Cost: one more run of test_guards_fail, about 200 s of the `checks` job (measured on the Mac mini: 272 s on the copy, 276 s on the
private tree, 8 cores). The coordinator chose this over a job of its own on 2026-12-17: no change to .gitlab-ci.yml, to
scripts/check_ci_merge.py or to the six required jobs.

Negative self-test: scripts/test_guards_fail.py cannot start this one (its copies have no git), so the mode's two halves are read
here: the release's step and `--public-checks` must call one function.

Run: python3 scripts/test_public_copy_guards.py
"""
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SYNC = ROOT / "scripts" / "sync-public.sh"
MODE = "--public-checks"
#: The line the sync prints for test_guards_fail: its own last line after the mark.
GUARDS_LINE = re.compile(r"test_guards_fail\s+✓ (.*)")


class PublicCopyChecks:
    """One run of the sync's `--public-checks` on a folder of its own, and what it said."""

    def __init__(self):
        self.absent = self.why_absent()

    @staticmethod
    def why_absent():
        """Why there is no copy to make here, or nothing."""
        if not SYNC.is_file():
            return "no scripts/sync-public.sh in this tree: it makes the copy"
        if not (ROOT / ".git").exists():
            return "no git in this tree: the copy is git's list of files"
        if MODE not in SYNC.read_text(encoding="utf-8"):
            # Said before the start: the sync with no such mode takes an unknown word for a real run.
            return None
        return ""

    def problems(self):
        if self.absent is None:
            return [f"{SYNC.relative_to(ROOT)} has no {MODE} mode: the checks of the copy cannot be asked"]
        if self.absent:
            return []
        text = SYNC.read_text(encoding="utf-8")
        calls = re.findall(r"^\s*public_checks \"\$[A-Za-z_]+\"", text, re.M)
        if len(calls) < 2:
            return [f"{SYNC.relative_to(ROOT)}: the release's step and {MODE} must both call public_checks, found {len(calls)}"]
        folder = Path(tempfile.mkdtemp(prefix="caravan-public-copy-"))
        try:
            run = subprocess.run(["bash", str(SYNC), MODE, str(folder)], capture_output=True, text=True)
        finally:
            shutil.rmtree(folder, ignore_errors=True)
        self.said = run.stdout + run.stderr
        if run.returncode != 0:
            return [f"the checks the sync runs on the public copy fail on its files:\n{self.said}"]
        if not GUARDS_LINE.search(self.said):
            return [f"the sync's {MODE} did not say what test_guards_fail ran:\n{self.said}"]
        return []

    def summary(self):
        if self.absent:
            return f"SKIPPED — {self.absent}"
        files = re.search(r"набор копии: (\d+) файлов", self.said)
        return (f"{files.group(1) if files else '?'} files of the copy; the sync's guard list, testability_names, "
                f"test_cell_servers passed; test_guards_fail: {GUARDS_LINE.search(self.said).group(1)}")


def main():
    checks = PublicCopyChecks()
    bad = checks.problems()
    if bad:
        print("public copy guards: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        return 1
    print(f"public copy guards OK: {checks.summary()}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
