#!/usr/bin/env python3
"""A mark of the engine IDs is a filled star, and an ID's lit star is yellow, as the mockup's #final-build draws ★ (issue #720).

The marks draw their stars with the caravan's icons (#693): `favorite` for a mark, `favorite-add` for the star to press. An icon is a
stroke, and base.css gives the icon that is a pressed button's own child the accent (`:where(button, …):is(…, [aria-pressed="true"])
> .caravan-icon`, weight (0,3,0)). An ID's lit star is such a button: on the stand of 2026-12-20 it stood teal and hollow, where the
mockup has a yellow ★ — told from the empty ☆ by its colour alone, beside every marked ID (on its card then, in its engine's tile since #748).

A browser is not in CI, so the cascade is read from the text by the reading of test_hf_marks_css.py: the rules of base.css that reach
the icon, at rest and in a state to come (`:hover`, `:focus`); the heaviest rule gives a property, the later of two equal ones.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_hf_marks_css import Element, Selector, Sheet  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
FAILURES = []

# An ID in a tile of the build window's grid as engine-tile.js draws it (long attributes left out), and a chip of a model's marks.
ABOVE = tuple(Element(tag) for tag in (
    '<html lang="ru" data-theme="dark">',
    '<body data-t-page="machine">',
    '<div class="fit-grid">',
    '<div class="engine-tile is-fit" data-t="engine-tile">',
    '<div class="engine-tile-versions">',
    '<span class="engine-version-box">',
))
LIT = Element('<button type="button" class="fit-card-star is-on" data-fit-set="E1" data-fit-for="Qwen3-8B-GGUF" aria-pressed="true">')
DARK = Element('<button type="button" class="fit-card-star" data-fit-set="E3" data-fit-for="Qwen3-8B-GGUF" aria-pressed="false">')
SEEN = Element('<span class="fit-card-star is-on" aria-hidden="true">')
MARK = Element('<svg class="caravan-icon" data-icon="favorite" viewBox="0 0 24 24" aria-hidden="true" focusable="false">')
PRESS = Element('<svg class="caravan-icon" data-icon="favorite-add" viewBox="0 0 24 24" aria-hidden="true" focusable="false">')
CHIPS = Element('<div class="fit-chips" data-t="models-fits">')
CHIP = Element('<span class="fit-chip is-manual" data-t="model-fit" data-t-state="manual">')
#: The row of facts over the «Engine ID» step (launch-engine-stage.js EngineStage.fitFact, #748): «With this model — ★ marked».
FACT = (Element('<div class="stage-facts" data-t="machine-build-engine-facts" data-t-id="E1">'), Element("<dl>"),
        Element('<div data-t="machine-build-fact" data-t-id="fit" data-t-state="known" title="marked">'), Element("<dd>"))
#: base.css's rule of a pressed button's own icon (#693), the one the lit star must hold its colour against.
PRESSED = (':where(button, a, summary, [role="button"]):not(:where(.topbar *)):is(:hover, :focus-visible, [aria-pressed="true"], '
           '[aria-selected="true"]):not(:disabled, [aria-disabled="true"]) > :is(.caravan-icon, .caravan-mark)')


def check(ok, message):
    if not ok:
        FAILURES.append(message)


def given(rules, chain, states):
    """What the rules that reach the chain's last element give it: each property from the heaviest rule, the later of two equal ones."""
    out = {}
    for selector, said in rules:
        if selector.reaches(chain) not in ((True, None) if states else (True,)):
            continue
        for prop, value in said.items():
            if prop not in out or selector.weight() >= out[prop][0].weight():
                out[prop] = (selector, value)
    return {prop: value for prop, (_selector, value) in out.items()}


def main():
    base = Sheet(ROOT / "static/css/base.css")
    lit, dark, seen, chip = ABOVE + (LIT, MARK), ABOVE + (DARK, PRESS), ABOVE + (SEEN, MARK), (ABOVE[0], ABOVE[1], CHIPS, CHIP, MARK)
    # The reading itself first: base.css's rule of a pressed button's icon reaches the lit star's icon, and without the marks' own rule
    # of that icon it would give it the accent — the very look of the stand of 2026-12-20. A guard that cannot go red is decoration.
    pressed = [(selector, said) for selector, said in base.rules if selector.text == PRESSED]
    check(len(pressed) == 1, "the reading: base.css's rule of a pressed button's own icon (#693) is not found as it is written here")
    check(all(selector.reaches(lit) is None for selector, _said in pressed), "the reading: the pressed button's rule must reach the lit star's icon in a state")
    check(Selector(".fit-card-star.is-on > .caravan-icon").reaches(seen) is True, "the reading: `>` must step to the star")
    others = [(selector, said) for selector, said in base.rules if "fit-card-star" not in selector.text]
    check(given(others, lit, True).get("color") == "var(--accent-strong)", "the reading: without the marks' rule the lit star's icon must take the accent")

    for name, chain in (("an ID's lit star", lit), ("a viewer's lit star", seen)):
        for states in (False, True):
            where = "in a state (:hover, :focus…)" if states else "at rest"
            got = given(base.rules, chain, states)
            check(got.get("color") == "var(--yellow)", f"{name}, {where}: its icon is drawn {got.get('color')!r}, not the yellow of the mockup's ★")
            check(got.get("fill") == "currentcolor", f"{name}, {where}: its icon is filled {got.get('fill')!r}, a hollow ☆ beside the empty stars")
    check(given(base.rules, dark, False).get("fill") == "none", "an empty star stays an outline ☆ at rest: its icon must not be filled")
    check(given(base.rules, chip, False).get("fill") == "currentcolor", "a chip's mark (★ marked) must be a filled star, as the mockup's")
    # The row of facts says the same mark in words, and its star is the one its ID wears in the tile: a hollow one there means «not marked».
    fact = given(base.rules, ABOVE[:2] + FACT + (MARK,), False)
    check((fact.get("color"), fact.get("fill")) == ("var(--yellow)", "currentcolor"), f"the star of the row of facts must be the lit star of the tile, yellow and filled: {fact.get('color')!r}, {fact.get('fill')!r}")

    if FAILURES:
        print("FAIL: the stars of the engine IDs' marks")
        for failure in FAILURES:
            print(" -", failure)
        return 1
    print("OK: a mark is a filled star, an ID's lit star yellow over base.css's pressed icon, an empty star an outline")
    return 0


if __name__ == "__main__":
    sys.exit(main())
