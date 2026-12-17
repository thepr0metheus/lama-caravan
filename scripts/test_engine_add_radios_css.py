#!/usr/bin/env python3
"""Value snapshot: the radios of the window «Add an engine by link» (engines.css, engine-add-view.js), issue #248.

cards.css gives every input of a page `width: 100%` and `height: 42px`. The window's choices — the machine to look on, the machine
to install on, the engine when a link names several packages — are radios in `label.engine-add-machine` inside
`fieldset.engine-add-machines`. Before #248 a radio took the whole row as a 42 px circle in the middle and pushed its words to the
right edge, where they wrapped by syllables (the Mac mini's name as "…-mini- / m1"); a fieldset, as wide as its content by default, let an engine's
long description run past the window. Read from the stylesheets' text, as a browser is not in CI (scripts/_css_rules.py).

Each claim has a positive and a negative pin.

Run: python3 scripts/test_engine_add_radios_css.py
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

_fail = []

RADIO = '.engine-add-machine input[type="radio"]'
FIELDSET = ".engine-add-machines"


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def declared(rules, selector):
    merged = {}
    for sel, decl in rules:
        if sel == selector:
            merged.update(decl)
    return merged


def main():
    engines = CssRules.rules((ROOT / "static" / "css" / "engines.css").read_text(encoding="utf-8"))
    cards = CssRules.rules((ROOT / "static" / "css" / "cards.css").read_text(encoding="utf-8"))

    # The reason the rule exists: the page-wide input rule still sizes every input.
    page = declared(cards, "input")
    check(page.get("width") == "100%" and page.get("height") == "42px",
          "cards.css still sizes every input to 100% x 42px (the rule this window overrides)")

    radio = declared(engines, RADIO)
    check(radio.get("width") == "auto", "a radio of the window is as wide as a radio, not the row")
    check(radio.get("height") == "auto", "a radio of the window is as tall as a radio, not 42 px")
    check(radio.get("flex") == "none", "a radio does not grow or shrink beside its words")
    check(radio.get("width") != page.get("width"), "negative pin: the window's radio is not the page's 100%")

    check(CssRules.specificity(RADIO) > CssRules.specificity("input"),
          "the window's radio rule outweighs the page's input rule whatever their order")

    fieldset = declared(engines, FIELDSET)
    check(fieldset.get("min-width") == "0", "the choice's fieldset may be narrower than its content")
    check(fieldset.get("min-width") not in (None, "min-content", "auto"),
          "negative pin: the fieldset is not left at its default, as wide as its longest line")

    about = declared(engines, ".engine-add-choice-about")
    check(about.get("text-overflow") == "ellipsis" and about.get("white-space") == "nowrap",
          "an engine's long description ends in an ellipsis inside the window")

    if _fail:
        print(f"\n{len(_fail)} check(s) failed")
        sys.exit(1)
    print("\nengine add radios css: ok")


if __name__ == "__main__":
    main()
