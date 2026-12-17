#!/usr/bin/env python3
"""Guard: the repository names the Papyrus schemes by the names the server answers, without the dropped prefix.

The schemes were renamed on 2026-10-30 and lost the `pp-` prefix; a reference that kept it is a dead address, and the
operator following a link from AGENTS.md into a scheme lands on 404 (issue #292, found 2026-11-28).

Fails when: a tracked file spells a scheme name with the dropped prefix — the prefix glued to `gitlab-code`, `caravan-`,
`lan-app-name`, `lan-root-ca`, `apps-` or `spider-monkey-`. CHANGELOG.md keeps the words of the day it was written and is
said nothing about where a link leads; it is skipped.
Negative self-test: scripts/test_guards_fail.py.

Run: python3 scripts/check_papyrus_links.py
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKIP_DIRS = {".git", "__pycache__", "node_modules", "var", "logs", "target"}


class PapyrusLinks:
    """The repository's references to Papyrus schemes, held to the names the server answers."""

    #: The dead form: the dropped prefix glued to a live name. Every family of schemes named here has lost the prefix the
    #: same way; a new family is named when it is first referenced.
    DEAD = re.compile(r"pp-(gitlab-code|caravan-|lan-app-name|lan-root-ca|apps-|spider-monkey-)")

    #: History is not a pointer: CHANGELOG.md keeps the words of its day, and the issue says it is not edited.
    SKIPPED = {"CHANGELOG.md"}

    def __init__(self, root: Path = ROOT):
        self.root = root

    def files(self):
        # The tracked files where git answers; a tree without a git folder (a copy a self-test walks) is walked instead.
        if (self.root / ".git").exists():
            found = subprocess.run(["git", "ls-files"], cwd=self.root, capture_output=True,
                                   text=True, check=True).stdout.splitlines()
        else:
            found = [str(p.relative_to(self.root)) for p in self.root.rglob("*")
                     if p.is_file() and not SKIP_DIRS.intersection(p.relative_to(self.root).parts)]
        return [rel for rel in found if rel not in self.SKIPPED]

    def problems(self):
        out = []
        for rel in self.files():
            try:
                text = (self.root / rel).read_text(encoding="utf-8")
            except (OSError, UnicodeDecodeError):
                continue                      # a binary says nothing about scheme names
            for number, line in enumerate(text.splitlines(), start=1):
                dead = self.DEAD.search(line)
                if dead:
                    out.append(f"{rel}:{number}: {dead.group(0)!r} answers 404 — the schemes lost the prefix on 2026-10-30")
        return out


def main():
    links = PapyrusLinks()
    problems = links.problems()
    if problems:
        print("papyrus links: FAILED")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"papyrus links OK: {len(links.files())} tracked files name the schemes by the names the server answers")
    return 0


if __name__ == "__main__":
    sys.exit(main())
