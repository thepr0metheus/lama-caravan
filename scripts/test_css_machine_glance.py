#!/usr/bin/env python3
"""Value snapshot: a machine's card on the main board opens its page as a whole, and its name does not light up on its own (1.3.650);
the processor's row names its RAM's bar (issue #82).

The owner, 2026-10-26, with a screenshot of the board: "I don't like that the machine's name stands out — a tap on the block leads
to the same page anyway". The card is the way into the machine's page (main.js); its name is a link only for the keyboard and a click with
a modifier (a new tab). Under the pointer the name was underlined by itself, and read as a second way somewhere else.

Issue #82 (2026-11-14): on the card the processor's row stood as "CPU 0.9% … RAM 49.6/60.5 GB" over one bar, the RAM's: 82% of the
machine's memory read as a processor at 82%. The RAM is a line of its own now (machine-cpu.js): its word, its bar, its figures.

A browser is not in CI, so what the stylesheets say is read from their text (scripts/_css_rules.py). Pinned:
  - the card answers the pointer — it says it opens (cursor) and its border lights up on hover;
  - the name under the pointer is the card's text: no underline, its colour the card's; negative: no rule underlines it on hover;
  - the keyboard still sees where it is: the name is underlined on focus-visible;
  - the RAM's line (static/css/monitor.css) is a row of its word, its bar and its figures: the bar takes what the two leave, with no margin
    of its own; a fill that is not measured (hidden) is not drawn — an empty bar must not read as a full one either;
  - on the glance the processor's head and its cells stand on the first line, and the RAM's line spans the second; negative: no rule
    places the RAM's bar itself under the processor's head any more (the rule that drew it there);
  - of a graphics card's line «GPU 0», its name and its figures, the name alone gives way (#794): all three did, and «431.50 Вт», a sign longer than
    «431.50W», broke the other two in two at 1196 px. How it looks at each width: scripts/test_js_board_widths_chrome.py, which needs a browser.

Run: python3 scripts/test_css_machine_glance.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CSS = (ROOT / "static" / "css" / "topology-board.css").read_text(encoding="utf-8")
ROWS = (ROOT / "static" / "css" / "monitor.css").read_text(encoding="utf-8")
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def declared(selector, css=CSS):
    """The declarations of every rule that names this selector, alone or among others — the later over the earlier."""
    merged = {}
    for sel, decl in CssRules.rules(css):
        if selector in [s.strip() for s in sel.split(",")]:
            merged.update(decl)
    return merged


def named(selector, css=CSS):
    """Whether any rule names this selector."""
    return any(selector in [s.strip() for s in sel.split(",")] for sel, _decl in CssRules.rules(css))


CARD, CARD_HOVER = declared(".machine-glance"), declared(".machine-glance:hover")
NAME, NAME_HOVER = declared(".machine-glance .machine-name"), declared(".machine-glance .machine-name:hover")
NAME_FOCUS = declared(".machine-glance .machine-name:focus-visible")

print("a machine's card on the main board:")
check(CARD.get("cursor") == "pointer" and "border-color" in CARD_HOVER,
      "the card answers the pointer: it says it opens, and its border lights up on hover")
check(NAME.get("text-decoration") == "none" and NAME.get("color") == "inherit",
      "the name is the card's text: no underline, the card's colour")
check("text-decoration" not in NAME_HOVER and "color" not in NAME_HOVER,
      "defect-history (the owner, 2026-10-26): the name does not light up under the pointer — the whole card opens the same page, "
      "and an underlined name read as a second way somewhere else")
check(NAME_FOCUS.get("text-decoration") == "underline",
      "the keyboard still sees where it is: the name is underlined on focus-visible")

LINE, LINE_BAR = declared(".node-ram-line", ROWS), declared(".node-ram-line > .node-ram-bar", ROWS)
UNMEASURED = declared(".node-ram-bar > span[hidden]", ROWS)
print("the processor's row and the RAM's own line (issue #82):")
check(LINE.get("display") == "flex" and LINE.get("align-items") == "center",
      "the RAM's line is a row: its word, its bar and its figures side by side")
check(LINE_BAR.get("flex") == "1 1 auto" and CssRules.px(LINE_BAR.get("margin")) == 0,
      "the bar takes what the word and the figures leave, with no margin of its own in the line")
check(UNMEASURED.get("display") == "none",
      "negative: a fill that is not measured is not drawn (the bar's own `display: block` would draw it over `hidden`)")
GLANCE_LINE = declared(".machine-glance .node-cpu-row > .node-ram-line")
GLANCE_META = declared(".machine-glance .node-cpu-row > .node-gpu-meta")
check(GLANCE_LINE.get("grid-column") == "1 / -1" and GLANCE_LINE.get("grid-row") == "2"
      and GLANCE_META.get("grid-row") == "1" and GLANCE_META.get("grid-column") == "2",
      "on the glance the processor's cells stand on the head's line, and the RAM's line spans the second")
check(not named(".machine-glance .node-cpu-row > .node-ram-bar"),
      "defect-history (issue #82): no rule places the RAM's bar itself under the processor's head — that bar read as the processor's load")

NUMBER, FIGURES = declared(".machine-glance .node-gpu-head > strong"), declared(".machine-glance .node-gpu-util")
CALLED = declared(".node-gpu-name", ROWS)
print("a graphics card's line (#794):")
check(all((one.get("flex"), one.get("white-space")) == ("none", "nowrap") for one in (NUMBER, FIGURES)),
      "«GPU 0» and the figures keep their line: neither gives way, neither breaks")
check(CALLED.get("overflow") == "hidden" and CALLED.get("text-overflow") == "ellipsis" and "flex" not in CALLED,
      "the card's name gives way, and ends with an ellipsis")

if _fail:
    print(f"\ncss machine glance FAILED: {len(_fail)}")
    sys.exit(1)
print("\ncss machine glance OK")
