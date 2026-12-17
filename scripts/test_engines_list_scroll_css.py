#!/usr/bin/env python3
"""Value snapshot: the engines column scrolls instead of squeezing its own parts (engines.css, engine-list.js), issue #256.

`.engines-list` is a flex column with a height cap and its own scroll. Flex shrink runs before that scroll: while the list of
engines overflowed, every child that may shrink was given a smaller share of the height. A button may shrink — `min-height: 0`
in ui.css —, so «＋ Add by link» was drawn 2,2 px tall with its words lying on the sliver (v2.1.48, a 954 px window, the owner,
2026-11-23). Read from the stylesheets' text, as a browser is not in CI (scripts/_css_rules.py).

Each claim has a positive and a negative pin.

Run: python3 scripts/test_engines_list_scroll_css.py
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

_fail = []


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
    ui = CssRules.rules((ROOT / "static" / "css" / "ui.css").read_text(encoding="utf-8"))

    column = declared(engines, ".engines-list")
    check(column.get("display") == "flex" and column.get("flex-direction") == "column",
          "the column is a flex column — the layout whose shrink runs before the scroll")
    check("auto" in column.get("overflow-y", "") and "calc" in column.get("max-height", ""),
          "the column is capped and scrolls by itself: that is the answer to a full list")

    parts = declared(engines, ".engines-list > *")
    check(parts.get("flex-shrink") == "0",
          "a part of the column keeps its height: the search, the row of jobs, the row of the buttons, the groups")
    check(parts.get("flex-shrink") is not None and parts.get("flex-shrink") != "1",
          "negative pin: the parts are not left at the default shrink of 1, which is what flattened the button")

    row = declared(engines, ".engines-add")
    check("height" not in row and "min-height" not in row,
          "negative pin: the squeeze is not hidden by pinning the button's row to a height of pixels")

    button = declared(ui, ".ui-btn--main")
    check(button.get("height") == "var(--ui-h-main)",
          "the button is still as tall as the parts' token says — nothing was hardcoded to answer the bug")
    check(declared(ui, ".ui-btn").get("min-height") == "0",
          "the button may still shrink in general (the guard sits on this column, not on every button of the caravan)")

    if _fail:
        print(f"\n{len(_fail)} check(s) failed")
        sys.exit(1)
    print("\nengines list scroll css: ok")


if __name__ == "__main__":
    main()
