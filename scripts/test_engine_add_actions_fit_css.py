#!/usr/bin/env python3
"""Value snapshot: the window «Add an engine by link» keeps its step's buttons inside itself (engines.css, engine-add-view.js), issue #249.

The window is at most `calc(100dvh - 40px)` tall, so in a short browser window a long step does not fit it. Before #249 the window
scrolled as a whole (`overflow-y: auto` on the modal) and the step's footer stood at the end of its body: «Back» and «Add to the caravan»
of the licence step were cut by the window's lower edge, and came into view only at the very end of the scroll. Now the window is a
column that does not scroll itself: its head, its row of steps, its failure and the step's footer keep their place, and the body — the
step, or the guide of «How it works» — is what scrolls between them. Read from the stylesheets' text, as a browser is not in CI
(scripts/_css_rules.py).

Each claim has a positive and a negative pin.

Run: python3 scripts/test_engine_add_actions_fit_css.py
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from _css_rules import CssRules  # noqa: E402

_fail = []

WINDOW = "#engineAddOverlay .modal.engine-add"
# What stays of the window while its step scrolls: the head, the row of steps, the failure, the step's buttons.
FIXED = [".engine-add > .dlg-head", ".engine-add > .engine-add-steps", ".engine-add > .engine-add-error",
         ".engine-add > .engine-add-actions"]
# What scrolls in its place: the step's body, and the guide of «How it works», which stands in the same place.
SCROLLS = [".engine-add-body", ".engine-add-guide"]


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def declared(rules, selectors):
    """The declarations of the rules that speak of `selectors` (one or several), later ones winning as the cascade does."""
    wanted = {selectors} if isinstance(selectors, str) else set(selectors)
    merged = {}
    for sel, decl in rules:
        if sel in wanted:
            merged.update(decl)
    return merged


def main():
    engines = CssRules.rules((ROOT / "static" / "css" / "engines.css").read_text(encoding="utf-8"))

    # The reason the rule exists: a step of five parts is taller than the window the browser gives it.
    window = declared(engines, WINDOW)
    check(window.get("max-height", "").startswith("calc(100dvh"),
          "the window is still at most the browser's height (so a long step has to give somewhere)")
    check(window.get("display") == "flex" and window.get("flex-direction") == "column",
          "the window is a column: its parts stand one under another")
    check(window.get("overflow") == "hidden" and "overflow-y" not in window,
          "the window does not scroll itself (negative pin: it is not left the `overflow-y: auto` that cut the buttons)")

    fixed = declared(engines, FIXED)
    check(len(FIXED) == len({CssRules.subject(sel) for sel in FIXED}) and fixed.get("flex") == "none",
          "its head, its steps, its failure and the step's buttons keep their place and are never squeezed")
    check(any(sel.startswith(".engine-add > ") and CssRules.subject(sel) == ".engine-add-actions" for sel, _ in engines),
          "negative pin: the buttons are read as the window's own footer, a direct child — a footer left inside the body would not be")

    scrolls = declared(engines, SCROLLS)
    check(scrolls.get("overflow-y") == "auto", "the step is what scrolls between them, the guide of «How it works» too")
    check(scrolls.get("flex", "").split(" ")[0] == "1" and scrolls.get("min-height") == "0",
          "the step takes the room left and may be shorter than its content (negative pin: without min-height it would push the buttons out)")

    parts = declared(engines, [f"{sel} > *" for sel in SCROLLS])
    check(parts.get("flex") == "none",
          "a part of the step keeps the height its content asks for (#256: a scrolling flex column squeezes its children before it scrolls)")

    if _fail:
        print(f"\n{len(_fail)} check(s) failed")
        sys.exit(1)
    print("\nengine add actions fit css: ok")


if __name__ == "__main__":
    main()
