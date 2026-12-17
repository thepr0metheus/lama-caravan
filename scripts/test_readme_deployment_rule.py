#!/usr/bin/env python3
"""README's «Deployment Rule» tells how a release starts as the controller starts it (issue #657, step 2), and the install step
that starts the controller tells the same (issue #709).

Since 2026-11-08 the controller starts a new release in its own place: `exec` in the same process, the entry's socket and the
board's handed over open (`CARAVAN_HAND_OVER`, rust/crates/admin/src/hand_over.rs), the proxy answering on; the container does not
restart. docs/operations.md and docs/architecture.md said so; README's section went on telling the restart of 2.1.0, where the
controller ended and the container's restart policy started the new one, with the board and the entry gone meanwhile. README goes
to the public copy: a reader there expected a break at every delivery. A controller of 2.1.0 has no hand-over at all, so the first
update from it still goes the old way, and the section must say that too.

This reads the section and holds it to those facts, by the words that carry them.

«Install On the controller», step 3, went on after #657 telling the old story: «A new release relies on that restart». The restart
still matters there — for a crash, for the first update from 2.1.0, for a release that cannot be handed the sockets
(rust/crates/admin/src/release_watch.rs) — but not for each release. The step must send the reader to the section above and say
that a new release starts in place; it must not tell the restart as the way a release starts.

Run: python3 scripts/test_readme_deployment_rule.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
README = ROOT / "README.md"
HEADING = "## Deployment Rule"

#: (words the section must hold, the fact they carry)
SAYS = [
    ("`exec`", "the new release is started by exec, in the same process"),
    ("CARAVAN_HAND_OVER", "the sockets are handed to the new program open"),
    ("does not restart", "the container does not restart"),
    ("goes on answering", "the proxy that answers goes on answering"),
    ("2.1.0", "the first update from 2.1.0 goes the old way, with a break"),
]
#: (words the section must not hold, the old story they told)
OLD = [("whatever keeps it running starts the new one: in a container its restart policy, with no new image",
        "the container's restart starts each release")]


INSTALL = "## Install On the controller"
#: (words step 3 of «Install On the controller» must hold, the fact they carry)
INSTALL_SAYS = [
    ("[Deployment Rule](#deployment-rule)", "where a new release's start is told"),
    ("in its own place", "a new release starts in the controller's own place"),
]
#: (words step 3 must not hold, the old story they told)
INSTALL_OLD = [("relies on that restart", "a new release needs the restart")]


class Section:
    """One `## ` section of README, its lines joined by single spaces; None when README has no such heading."""

    @staticmethod
    def body(text, heading):
        match = re.search(rf"^{re.escape(heading)}\n(.*?)(?=^## |\Z)", text, re.S | re.M)
        return match.group(1) if match else None


class InstallStep:
    """Step 3 of «Install On the controller», the one that starts the controller, and what it says against the facts."""

    def __init__(self, text):
        section = Section.body(text, INSTALL)
        match = re.search(r"^3\. (.*?)(?=^\d+\. |\Z)", section, re.S | re.M) if section is not None else None
        self.body = " ".join(match.group(1).split()) if match else None

    def problems(self):
        if self.body is None:
            return [f"README.md has no step 3 in «{INSTALL}»"]
        return ([f"step 3 of «{INSTALL}» does not say {fact}: no «{words}»" for words, fact in INSTALL_SAYS if words not in self.body]
                + [f"step 3 of «{INSTALL}» still says {fact}: «{words}»" for words, fact in INSTALL_OLD if words in self.body])


class DeploymentRule:
    """README's section, its lines joined by single spaces, and what it says against the facts."""

    def __init__(self, text):
        section = Section.body(text, HEADING)
        self.body = " ".join(section.split()) if section is not None else None

    def problems(self):
        if self.body is None:
            return [f"README.md has no «{HEADING}» section"]
        return ([f"it does not say {fact}: no «{words}»" for words, fact in SAYS if words not in self.body]
                + [f"it still says {fact}: «{words}»" for words, fact in OLD if words in self.body])


def main():
    text = README.read_text(encoding="utf-8")
    bad = DeploymentRule(text).problems() + InstallStep(text).problems()
    if bad:
        print("readme deployment rule: FAILED", file=sys.stderr)
        for line in bad:
            print(f"  - {line}", file=sys.stderr)
        print("  the facts are in docs/operations.md, «What restarts what», and rust/crates/admin/src/hand_over.rs", file=sys.stderr)
        return 1
    print(f"readme deployment rule OK: the section says {len(SAYS)} facts of the start in place and not the restart of 2.1.0, "
          f"and step 3 of «{INSTALL}» sends the reader there")
    return 0


if __name__ == "__main__":
    sys.exit(main())
