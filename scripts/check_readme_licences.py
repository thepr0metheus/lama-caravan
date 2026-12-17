#!/usr/bin/env python3
"""Guard: every engine the caravan runs has its licence stated in the README's «Model licences» table (issue #232).

The table is where a reader checks what an assembly may be put in front of paying users; an engine missing from it reads as
「no restriction」, which is absence drawn as a normal value (patterns #3). The engines below are the ratchet baseline: each
was found absent on 2026-11-26 (issue #232's попутно, helper #233) and is now stated. The list only grows when a new engine
lands, and a new engine's MR must add its row here and to the table together.

Fails when: the «Model licences» section is missing, or a named engine has no row whose first cell names it — a mention
in the licence cell or in prose is not a row (the defect test_guards_fail.py exists for: a name found elsewhere reads as green).
Negative self-test: scripts/test_guards_fail.py (a row deleted; a name left in the licence cell only).

Run: python3 scripts/check_readme_licences.py
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class ReadmeLicences:
    """The «Model licences» section of the README, and the engines it must name."""

    # The engines whose licence the table must state. A curated baseline (like the i18n allowlist): the names are the
    # runners' own, as the README's engine table spells them; the reason is issue #232 — a reader must not read a missing
    # row as 「free to use」.
    ENGINES = ["Basalt", "InferSSD", "transcribe.cpp", "MiniCPM-o", "PersonaPlex", "LFM2.5-Audio"]

    def __init__(self, root=ROOT):
        self.text = (root / "README.md").read_text(encoding="utf-8")

    def section(self):
        m = re.search(r"^## Model licences\s*$(.*?)(?=^## )", self.text, re.M | re.S)
        return m.group(1) if m else None

    def problems(self):
        sec = self.section()
        if sec is None:
            return ["README has no «## Model licences» section"]
        cells = [line.split("|")[1] for line in sec.splitlines() if line.startswith("|")]
        return [f"{e} has no row naming it in «Model licences»" for e in self.ENGINES
                if not any(e in cell for cell in cells)]


def main():
    problems = ReadmeLicences().problems()
    if problems:
        print("readme licences: FAILED")
        for p in problems:
            print(f"  - {p}")
        return 1
    print(f"readme licences: ok — {len(ReadmeLicences.ENGINES)} engines' licences stated in «Model licences»")
    return 0


if __name__ == "__main__":
    sys.exit(main())