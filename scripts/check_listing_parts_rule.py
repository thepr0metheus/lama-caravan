#!/usr/bin/env python3
"""The completeness of a split set is the runner's rule, asked of one place (issue #213).

The defect this guard is for: the listing counts the parts a file's NAME says, beside the
runner that knows better. ISTA-DASLab's DeepSeek-V4.1-Flash set names six parts and brings
five — the sixth is the Engram, named apart, and does not exist on HF — and the listing
called the whole set short forever: a «?» on what lay whole, and the operator re-downloaded
it. The rule lives in strata-ds (`SIX_PART_SETS_BRING`, `parts_brought`); a start asks it
(fleet/start.rs `with_parts`), and the listing asks the same (models/listing.rs
`runner_parts`). A second copy of the count drifts from the runner the first time the
layout changes — the defect back.

Four accounts:
  1. The rule's constant stands once, in domain/runner/strata_ds.rs — nowhere else in the
     Rust or the JS.
  2. `fn parts_brought(` is defined only by the trait (domain/runner/mod.rs, the default
     None) and the runner that has the rule (strata_ds.rs).
  3. Both readers ask: models/listing.rs and fleet/start.rs call `.parts_brought(`.
  4. The measured case is pinned on both sides: the Rust listing tests and the JS list pin
     carry the five-of-six set (issue #213).

Run: python3 scripts/check_listing_parts_rule.py
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RULE_HOME = "rust/crates/admin/src/domain/runner/strata_ds.rs"
TRAIT_HOME = "rust/crates/admin/src/domain/runner/mod.rs"
LISTING = "rust/crates/admin/src/models/listing.rs"
START = "rust/crates/admin/src/fleet/start.rs"


def holders(needle):
    found = []
    for path in sorted((ROOT / "rust/crates").rglob("*.rs")):
        if needle in path.read_text(encoding="utf-8"):
            found.append(str(path.relative_to(ROOT)))
    for path in sorted((ROOT / "static/js").rglob("*.js")):
        if needle in path.read_text(encoding="utf-8"):
            found.append(str(path.relative_to(ROOT)))
    return found


def main():
    problems = []
    constant = holders("SIX_PART_SETS_BRING")
    if constant != [RULE_HOME]:
        problems.append(f"SIX_PART_SETS_BRING stands in {constant}, not once in {RULE_HOME}: a second copy of the count drifts from the runner")
    definers = holders("fn parts_brought(")
    if definers != sorted([TRAIT_HOME, RULE_HOME]):
        problems.append(f"`fn parts_brought(` is defined in {definers}, not by the trait ({TRAIT_HOME}) and the runner with the rule ({RULE_HOME})")
    for reader in (LISTING, START):
        if ".parts_brought(" not in (ROOT / reader).read_text(encoding="utf-8"):
            problems.append(f"{reader} no longer asks `.parts_brought(`: it counts the name alone, and the runner's rule goes unread")
    for pin, anchor in (
        ("rust/crates/admin/src/models/listing/tests.rs", "GSQ-RCO-IQ2_XS-00001-of-00006"),
        ("scripts/test_js_machine_models.py", "parts: 5, partsFound: 5"),
    ):
        text = (ROOT / pin).read_text(encoding="utf-8")
        if "issue #213" not in text or anchor not in text:
            problems.append(f"{pin} no longer pins the five-of-six set of issue #213: the rule's case is held to nothing")

    if problems:
        print("listing parts rule: FAILED — the completeness of a set has a second home, or a reader asks the name alone")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print("listing parts rule OK: the count lives in strata-ds, the listing and the start both ask parts_brought, both sides pin the case")
    return 0


if __name__ == "__main__":
    sys.exit(main())