#!/usr/bin/env python3
"""Value snapshot: a launch field's hint keeps clear of the field above it (issue #33).

The owner, 2026-11-12: «нижний текст слипся с верхним элементом». The hint under a field's input
(launch-fields.js LaunchFields.field, span.am-hint) had room only inside the .launch-fields grid,
and even there the row gap alone read as stuck. The stylesheet must give the hint a margin of its
own wherever the chrome stands, and keep it on the grid's third row inside the shelf.

Run: python3 scripts/test_launch_field_css.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CSS = ROOT / "static" / "css"
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def declared(css, selector):
    merged = {}
    for sel, decl in CssRules.rules(css):
        if sel == selector:
            merged.update(decl)
    return merged


def problems(css):
    bad = []
    base = declared(css, ".am-hint")
    if base.get("display") != "block" or base.get("margin-top") != "var(--ui-s2)":
        bad.append("the hint has no room of its own outside the shelf grid: .am-hint needs display: block and margin-top: var(--ui-s2)")
    grid = declared(css, ".launch-fields .am-hint")
    if grid.get("margin-top") != "var(--ui-s2)":
        bad.append("inside the shelf the hint still sticks to the input: .launch-fields .am-hint needs margin-top: var(--ui-s2) over the row gap")
    if grid.get("grid-area") != "3 / 1 / 4 / -1":
        bad.append("the hint left the grid's third row: .launch-fields .am-hint needs grid-area: 3 / 1 / 4 / -1")
    return bad


def main():
    css = (CSS / "launch-settings.css").read_text(encoding="utf-8")
    print("the launch field's hint:")
    check(problems(css) == [], "the hint keeps clear of the field, in the shelf and outside it" + (f" — {'; '.join(problems(css))}" if problems(css) else ""))

    def named(find, replace, phrase):
        if find not in css:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        return any(phrase in line for line in problems(css.replace(find, replace, 1)))

    check(named(".am-hint { display: block; margin-top: var(--ui-s2); }", ".am-hint { display: block; }", "no room of its own"),
          "negative: the hint loses its margin outside the grid — named (the issue #33 bug)")
    check(named(".launch-fields .am-hint { grid-area: 3 / 1 / 4 / -1; min-height: 0; overflow: hidden; line-height: 1.35; overflow-wrap: anywhere; margin-top: var(--ui-s2); }",
                ".launch-fields .am-hint { grid-area: 3 / 1 / 4 / -1; min-height: 0; overflow: hidden; line-height: 1.35; overflow-wrap: anywhere; }", "still sticks"),
          "negative: inside the shelf the hint sticks to the input again — named")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  -", m)
        return 1
    print("launch field css OK: the hint keeps its distance")
    return 0


if __name__ == "__main__":
    sys.exit(main())