#!/usr/bin/env python3
"""Value snapshot: the confirm dialog stops at the window and its message and list scroll (form.css, #confirmOverlay).

A dialog taller than the screen hid its own buttons: deleting a cached quant listed ten file names, the dialog grew to 926 px, and
Cancel and Delete sat below the fold of a dialog that could not scroll (issue #257, a 851 px window, 2026-11-23). Read
from the stylesheet's text, as a browser is not in CI (scripts/_css_rules.py).

Each claim has a positive and a negative pin.

Run: python3 scripts/test_confirm_dialog_fit_css.py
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


def main():
    rules = CssRules.rules((ROOT / "static" / "css" / "form.css").read_text(encoding="utf-8"))

    def declared(selector):
        merged = {}
        for sel, decl in rules:
            if sel == selector:
                merged.update(decl)
        return merged

    dialog = declared("#confirmOverlay .modal")
    overlay = declared(".modal-overlay")
    list_ = declared("#confirmPath")
    keeps = declared("#confirmOverlay .modal > :not(#confirmPath):not(#confirmText)")
    message = declared("#confirmText")
    check(declared("#confirmOverlay").get("grid-template") == "minmax(0, 1fr) / minmax(0, 1fr)",
          "the overlay track stays inside the window even for a long message (#733)")
    check(message.get("overflow") == "auto" and message.get("min-height") == "1lh"
          and message.get("overflow-wrap") == "anywhere",
          "the warning can shrink to one readable line and scroll, even with an unbroken name")

    check(dialog.get("max-height") == "100%",
          "the dialog stops at the window: max-height 100% of the overlay's box inside its own padding")
    check(CssRules.px(dialog.get("max-height")) is None and "%" in dialog.get("max-height", ""),
          "negative: no pixel height is written here — the window's padding is counted once, by the overlay")
    check(overlay.get("position") == "fixed" and overlay.get("inset") == "0" and CssRules.px(overlay.get("padding")) == 20,
          "the box the 100% is taken from is the whole screen inside a 20 px margin")
    check(dialog.get("display") == "flex" and dialog.get("flex-direction") == "column",
          "one column, so a part of the dialog can be made to give way below its own content")
    check(keeps.get("flex-shrink") == "0",
          "only the warning and file list give way, the title, fields and buttons keep their height")
    check("auto" in list_.get("overflow", ""),
          "the file list scrolls inside itself: the room it is left with is enough to read the files")
    check(CssRules.px(list_.get("min-height")) is None and list_.get("min-height", "").endswith("em"),
          "the list keeps a floor of a few lines, so a short window does not hide the files being asked about")

    # Negative: the cap belongs to this dialog alone. The base `.modal` serves every other dialog, and a flex column
    # there would restyle windows this snapshot says nothing about (the history modal, the engine forms).
    base = declared(".modal")
    check(base.get("display") == "grid" and "max-height" not in base,
          "negative: the shared dialog box is left as it was — a grid with no height of its own")
    check("overflow" not in dialog,
          "negative: the dialog itself does not scroll — scrolling the whole dialog puts the buttons off the screen again")

    print()
    if _fail:
        print(f"confirm dialog fit css FAILED ({len(_fail)}):")
        for msg in _fail:
            print("  - " + msg)
        return 1
    print("confirm dialog fit css OK: the dialog stops at the window, its list scrolls, its buttons stay on screen")
    return 0


if __name__ == "__main__":
    sys.exit(main())
