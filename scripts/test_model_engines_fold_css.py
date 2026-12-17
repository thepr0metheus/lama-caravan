#!/usr/bin/env python3
"""Value snapshot: the opened choice of engine toggles is ONE line, and it opens toward the room its page has (static/css/base.css, hf-page.css), issue #177.

The engine marks of a model are a folded row of toggles; hover or focus opens the whole choice over the layout. It was opened as a wrapped box
capped at 264 px, which put the 23 toggles of the live registry on three lines — measured on v2.1.51 at 1432 px: 264 × 81,9 px, 10 + 10 + 3 toggles.
So it stood over the columns beside it (context, size) and, on /models, ran 174,1 px past `.mdl-main`, which hides what runs past its edge. The owner,
2026-11-17: «хочу выбор этих значков не в 3 строки а в одну». One line is the answer; which way it opens is the page's, and was measured page by page:
/models ends a model's row with the toggles (the fold's right edge is 14 px from the window's, so the line lies along the name column — 601,7 × 30 px,
0 px out of the window), the machine's list puts them before the marks column (555,8 × 28 px, 146,5 px inside the rack's edge), /hf puts them FIRST in
the repository's head (the room is the other way: 940,2 px right against 40 px left). Read from the stylesheets' text, as a browser is not in CI
(scripts/_css_rules.py).

Each claim has a positive pin; the defects the guard answers are put back one by one and must be named.

Run: python3 scripts/test_model_engines_fold_css.py
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

_fail = []
EDGES = ("left", "right")


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def declared(rules, selector):
    """Every declaration of every rule whose selector is exactly this one, the later one over the earlier."""
    merged = {}
    for sel, decl in rules:
        if sel == selector:
            merged.update(decl)
    return merged


def line_rules(rules):
    """The rules that reach the folded line of toggles, in any state (`... .model-engines-row ...` of any page)."""
    return [(sel, decl) for sel, decl in rules if ".model-engines-row" in sel]


def claims(base, hf):
    """What the two stylesheets say about the folded line of engine toggles, by value."""
    base_rules, hf_rules = CssRules.rules(base), CssRules.rules(hf)
    row, fold, sizer = declared(base_rules, ".model-engines-row"), declared(base_rules, ".model-engines-fold"), declared(base_rules, ".model-engines-sizer")
    opened = {}
    for sel, decl in base_rules:
        if sel.endswith(".model-engines-row") and (":hover" in sel or ":focus-within" in sel):
            opened.update(decl)
    on_hf = declared(hf_rules, ".hfp-engines .model-engines-row")
    # An absolutely positioned box anchored at BOTH edges is over-constrained: the used width is the specified one and `left` wins, quietly.
    anchored = [(sel, decl) for rules in (base_rules, hf_rules) for sel, decl in line_rules(rules) if any(e in decl for e in EDGES)]
    both = [(sel, decl) for sel, decl in anchored if len([e for e in EDGES if decl.get(e) not in (None, "auto")]) > 1]
    return {
        "the fold is what the opened line stands on": fold.get("position") == "relative",
        "the hidden sizer keeps the folded place in the flow": sizer.get("visibility") == "hidden" and sizer.get("position") in (None, "static"),
        "the line is an overlay over the layout, not a part of the row's flow": row.get("position") == "absolute",
        "the line opens toward the row's inside where a model's row ends with the toggles": row.get("right") == "0" and "left" not in row,
        "the line does open the other way where the toggles come first (/hf)": on_hf.get("left") == "0" and on_hf.get("right") == "auto",
        "the opened choice is one line, it does not wrap": opened.get("flex-wrap") == "nowrap",
        "the opened line is capped by the window, not by a count of pixels": "vw" in opened.get("max-width", ""),
        "the opened line scrolls by itself where the window cannot hold the whole set": opened.get("overflow-x") == "auto",
        "the opened line is still an overlay the eye reads as one box": opened.get("z-index") == "40"
            and opened.get("background") == "var(--panel)" and opened.get("padding") == "3px" and opened.get("box-shadow") == "var(--shadow)",
        "negative: a rule anchors the line at ONE edge — anchored at both, `left` wins quietly and the line ran 512 px past the window (measured)":
            not both,
        "negative: /hf says the edge and nothing else about the line": all(
            set(decl) <= set(EDGES) for sel, decl in line_rules(hf_rules) if ".hfp-engines" in sel),
    }


BASE = (ROOT / "static" / "css" / "base.css").read_text(encoding="utf-8")
HF = (ROOT / "static" / "css" / "hf-page.css").read_text(encoding="utf-8")
# The three-line box, put back the way it was written before issue #177.
WRAPPED = ("  z-index: 40; width: max-content; max-width: calc(100vw - 12px); background: var(--panel); padding: 3px; border-radius: 8px;"
          " box-shadow: var(--shadow);\n  flex-wrap: nowrap; overflow-x: auto;")
WRAPPED_OLD = "  z-index: 40; width: max-content; background: var(--panel); padding: 3px; border-radius: 8px; box-shadow: var(--shadow); flex-wrap: wrap; max-width: 264px;"
ROW_OPEN = ".model-engines-row { position: absolute; right: 0;"
HF_EDGE = ".hfp-engines .model-engines-row { left: 0; right: auto; }"


def main():
    for what, ok in claims(BASE, HF).items():
        check(ok, what)

    # Where the folded line is written: base.css owns the line whole, a page may say its edge and nothing else.
    rest = sorted({path.name for path in (ROOT / "static" / "css").glob("*.css") if path.name not in ("base.css", "hf-page.css")
                   and any(".model-engines-row" in sel for sel, _ in CssRules.rules(path.read_text(encoding="utf-8")))})
    check(not rest, "negative: the line is written in base.css and its edge in hf-page.css alone" + (f" — {', '.join(rest)} name it too" if rest else ""))

    def put_back(sheet, find, replace, phrase):
        css = BASE if sheet == "base" else HF
        name = "base.css" if sheet == "base" else "hf-page.css"
        if find not in css:
            # Read in its own tree this means the snapshot is stale; read on a tree without the fix (a guard run against `main`) it says the
            # rule this guard breaks to prove itself is simply not there. Both are red, and neither is a silent pass.
            check(False, f"the rule this guard breaks ({find[:34]!r}…) is not in {name} as this guard reads it — the fix is absent or the snapshot is stale")
            return
        changed = css.replace(find, replace, 1)
        got = claims(changed, HF) if sheet == "base" else claims(BASE, changed)
        check(any(not ok and phrase in what for what, ok in got.items()), f"negative: {phrase} — put back, it was noticed")

    for phrase in ("one line", "capped by the window", "scrolls by itself"):
        put_back("base", WRAPPED, WRAPPED_OLD, phrase)
    put_back("base", ROW_OPEN, ".model-engines-row { position: absolute; left: 0; right: 0;", "anchors the line at ONE edge")
    put_back("base", ROW_OPEN, ".model-engines-row { position: absolute; left: 0;", "opens toward the row's inside")
    put_back("base", ".model-engines-fold { position: relative;", ".model-engines-fold { display: inline-flex;", "the fold is what the opened line stands on")
    put_back("base", ".model-engines-sizer { display: inline-flex; align-items: center; gap: inherit; visibility: hidden; }",
             ".model-engines-sizer { display: none; }", "the hidden sizer keeps the folded place")
    put_back("hf", HF_EDGE, "", "does open the other way")

    if _fail:
        print(f"\n{len(_fail)} check(s) failed")
        sys.exit(1)
    print("\nmodel engines fold css: ok — one line, opening toward the room the page has")


if __name__ == "__main__":
    main()
