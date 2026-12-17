#!/usr/bin/env python3
"""Value snapshot: the four tabs of the engine card are drawn as the owner's variants of 2026-11-28 (issue #298).

The tabs of /engines' card were redrawn to the chosen variant of each: «Machines and versions» as a table of every machine the
controller asked with a strip of the copy on the NAS under it (variant В), «Parameters» as an emptiness named in the middle of the tab
(variant А), «Comments» as the feed first with the form of a new comment behind a button (variant А), «Description» as a passport, the
fields, and the way out of the caravan at the very bottom (variant А). The rules that carry those decisions are read from the
stylesheets' text, as a browser is not in CI (scripts/_css_rules.py): the height of a drawn card is measured once, offline, and is
recorded in the issue — no pixel claim is pinned here.

A picture is not everything the tab is for, and the negatives say so: the words of a state are not hidden behind a coloured dot, a
figure of the copies' quota is not drawn out of a bar, a control that works is not folded away by a stylesheet.

Since #499 (the page made easier, by a look at the live caravan) the frame around the card is pinned here too: the list's column wide
enough for the facts under an engine's name, a machine's name kept on one line in the table, the parts under the table opened by a
line of their own, and the requests of agents that are all decided drawn as a quiet line, not a framed box the width of the page.

Each claim has a positive and a negative pin.

Run: python3 scripts/test_engines_card_tabs_css.py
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


def hidden(rules, start):
    """Whether any rule about something starting with `start` hides it."""
    return any(sel.startswith(start) and decl.get("display") == "none" for sel, decl in rules)


def main():
    engines = CssRules.rules((ROOT / "static" / "css" / "engines.css").read_text(encoding="utf-8"))
    comments = CssRules.rules((ROOT / "static" / "css" / "comments.css").read_text(encoding="utf-8"))

    # ── «Machines and versions»: a table of the machines, and the strip of the copy.
    table = declared(engines, ".engines-versions")
    check(table.get("border-collapse") == "separate" and "var(--ui-line)" in table.get("border", "")
          and "var(--ui-r2)" in table.get("border-radius", ""),
          "the versions of the package stand in a box of the board's tables, not in a bare list")
    check("var(--ui-mono)" in declared(engines, ".engines-versions td:nth-child(2)").get("font-family", ""),
          "a machine's version is said in mono, as a version is said on the board")
    dot = declared(engines, ".engines-version-dot")
    check(dot.get("background") == "none" and "var(--ui-line-strong)" in dot.get("border", ""),
          "a machine that holds no package wears a hollow dot: an absence is drawn as an absence")
    for state, word in (("installed", "var(--ui-good)"), ("installing", "var(--ui-busy)"), ("failed", "var(--ui-bad)"),
                        ("interrupted", "var(--ui-bad)"), ("unreadable", "var(--ui-bad)")):
        rule = declared(engines, f'.engines-versions tr[data-t-state="{state}"] .engines-version-dot')
        check(word in rule.get("background", "") and word in rule.get("border-color", ""),
              f"a row of «{state}» carries that state in its dot too")
    check(not hidden(engines, ".engines-versions td:last-child"),
          "negative pin: the words of the state are not hidden behind the dot — the colour is never the whole saying")
    strip = declared(engines, ".engines-copy-strip")
    check(strip.get("display") == "flex" and strip.get("flex-wrap") == "wrap",
          "the copy on the NAS is one line that wraps: what it is, the version, how it stands, and the acts")
    check(declared(engines, ".engines-copy-strip .engines-card-copy-acts").get("margin-inline-start") == "auto",
          "the acts stand at the end of that line, where a hand looks last")
    meter = declared(engines, ".engines-copy-meter")
    check("999px" in meter.get("border-radius", "") and meter.get("overflow") == "hidden",
          "the copies' quota is a bar of the board's tokens")
    check("width" not in declared(engines, ".engines-copy-meter i"),
          "negative pin: the fill of the bar is not given a width in the stylesheet — only the controller's figures move it")
    check(not hidden(engines, ".engines-copy-foot"),
          "negative pin: the machine the copy comes from and the figures of the quota are not folded away under the line")

    # ── «Parameters»: an emptiness named, not a line in passing.
    empty = declared(engines, ".engines-empty")
    check("dashed" in empty.get("border", "") and empty.get("align-items") == "center",
          "an engine with no parameter says so in a framed place of its own, centered")
    check(not hidden(engines, ".engines-empty"),
          "negative pin: the emptiness is drawn, not hidden until a hand looks for it")
    check(declared(engines, ".engines-empty-ico").get("color") == "var(--ui-muted)",
          "the mark of the empty place is quiet: the words of it are the thing that matters")

    # ── «Description»: a passport, and the way out below the fields.
    passport = declared(engines, ".engines-pass")
    tracks = passport.get("grid-template-columns", "").replace("minmax(0, 1fr)", "1fr").split()
    check(passport.get("display") == "grid" and len(tracks) == 2 and tracks[0] == "max-content",
          "the passport is two columns: the word of a row, and what was said beside it")
    check(declared(engines, ".engines-pass dt").get("color") == "var(--ui-muted)"
          and declared(engines, ".engines-pass dd").get("margin") == "0",
          "the word of a row is quiet, the value stands beside it without the browser's indent")
    danger = declared(engines, ".engines-danger")
    check("var(--ui-bad)" in danger.get("border", "") and "var(--ui-s3)" in danger.get("padding", ""),
          "the way out of the caravan is a zone apart, marked by the colour of what cannot be taken back")
    check(declared(engines, ".engines-danger-acts").get("margin-inline-start") == "auto",
          "its button stands at the end of the zone, away from the fields a hand reaches for")
    check(not hidden(engines, ".engines-danger") and "order" not in danger,
          "negative pin: the zone is not moved or hidden by a stylesheet — the card draws it where it belongs")

    # ── #499: the frame around the card.
    layout = declared(engines, ".engines-layout")
    tracks = layout.get("grid-template-columns", "")
    check("minmax(300px, 440px)" in tracks,
          "the list's column is 440 px at most: the facts under an engine's name fit its row beside the marks of the machines")
    check("400px" not in tracks,
          "negative pin: not the 400 px at which the facts of 10 rows of 23 ended in «…»")
    check(declared(engines, ".engines-list .ui-row-value").get("letter-spacing") == ".15em",
          "a row's marks of the machines stand apart: the hollow and the filled one do not touch into one sign")
    check(declared(engines, ".engines-list .ui-row-facts").get("letter-spacing") is None,
          "negative pin: the air is the figure's alone, the facts under the name keep the page's letters")
    check(declared(engines, ".engines-versions td:first-child").get("white-space") == "nowrap",
          "a machine's name stands on one line of the table: «charlie-mac» is not broken in two beside a wide column of trials")
    check(declared(engines, ".engines-versions td:nth-child(4)").get("white-space") != "nowrap",
          "negative pin: the column of trials still wraps — it is the one with the long words")
    for part in (".engines-card-panel > .engines-journal", ".engines-card-panel > [data-engines-copy] > .engines-card-copy",
                 ".engines-card-panel > .engines-machines"):
        rule = declared(engines, part)
        check("var(--ui-line)" in rule.get("border-top", "") and rule.get("padding-top") == "var(--ui-s3)",
              f"{part.split('> ')[-1]} opens with a line of its own under the table: a part of the tab reads as a part")
    check(not hidden(engines, ".engines-card-panel >"),
          "negative pin: the parts are set apart by a line, none of them is folded away")
    decided = declared(engines, '.engine-trust[data-t-state="decided"]')
    check(decided.get("border") == "0" and decided.get("background") == "none",
          "requests that are all decided: a quiet line, no frame and no ground")
    waiting = declared(engines, ".engine-trust")
    check("var(--ui-line)" in waiting.get("border", "") and waiting.get("background") == "var(--ui-well)",
          "negative pin: a request that waits keeps its framed box — an administrator's word is asked there")
    check(declared(engines, '.engines-trust:has(> .engine-trust[data-t-state="decided"])').get("margin-top") == "var(--ui-s2)",
          "the quiet line stands closer to the incidents than a box did")

    # ── «Comments»: the feed first, the form behind its button.
    none = declared(comments, ".comment-none")
    check("dashed" in none.get("border", "") and none.get("align-items") == "center",
          "a feed with nothing in it names its emptiness in the middle of the tab")
    check(not hidden(comments, ".comment-none"),
          "negative pin: an empty feed is said, not left blank where a form used to stand")
    check(declared(comments, ".comment-form-fold").get("display") == "flex",
          "the way to fold the form again stands under it, in its own row")

    if _fail:
        print(f"\n{len(_fail)} check(s) failed")
        sys.exit(1)
    print("\nengines card tabs css: ok")


if __name__ == "__main__":
    main()
