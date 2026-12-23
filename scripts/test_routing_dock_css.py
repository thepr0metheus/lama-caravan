#!/usr/bin/env python3
"""Value snapshot: Routing's strip is always shown, under the columns, with nothing under it (issue #8).

The owner, issue #8, 2026-11-12: "давай этот блок внизу всегда отображать. под ним не должно быть контента.
а то блоки под ним прячутся". This replaces the decision of 2026-10-13/14 ("details in a strip below", hidden
when nothing was pointed at). The board still marks the idle strip `data-t-state="empty"` and keeps it `inert`
unless pinned (test_js_pool_board.py pins that, and that with nothing pointed at it keeps its last drawing and
starts from a hint, pool-dock.js emptyHtml); what the stylesheet must do is keep the strip ALWAYS THERE and put
it UNDER the columns, not over them.

Before: the strip was pulled up over the columns' foot by its own height (a top margin of minus its height) and
hidden when empty (`visibility: hidden`); the columns scrolled under it and reserved its height (`--pb-foot`) so
the last card could be lifted clear — and cards under the strip were cut. Now: the strip is the last child of the
board's box IN THE FLOW (top margin 0), always visible, flush with the board's foot; the columns end above it and
scroll inside themselves, reserving only their own room. Nothing hides under it.

This snapshot names a stylesheet in which

  - no rule hides the strip (`visibility: hidden`, `display: none`), empty or not: it is always shown;
  - the strip stands in the flow under the columns (its top margin is 0, not minus its height — a pull over the
    columns is the old overlay), flush with the board's foot (the board keeps no padding there, the strip no
    margin under it);
  - the columns do not reserve the strip's height (`--pb-foot` lower than the strip): they need only their own
    room now that nothing stands over them;
  - the strip's lines keep their height (`flex-shrink: 0`, the owner 2026-10-26: "I see bugs at the bottom").

It names, too, a stylesheet in which a label of the strip's path can wrap (2026-10-14): the labels stood in a
column of a fixed 58px, and "ID (POOLS)" broke into two lines over the next row. The column is as wide as its
longest label (`fit-content`, up to a limit), a label never wraps (`nowrap`), and one too long is cut with an
ellipsis.

And a grid of the strip whose column is as wide as its words ask for (issue #754): with two long names in «On the card now» the
column grew past its place, and the model's phrase, whole a moment ago, was cut by the edge beside the queue's settings.

Run: python3 scripts/test_routing_dock_css.py
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CSS = ROOT / "static" / "css" / "pool-board.css"

_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


class DockCss:
    """What a stylesheet says of the strip (`.pb-dock`): always shown, under the columns, holding its own."""

    STRIP = re.compile(r"\.pb-dock(?![\w-])")

    @classmethod
    def problems(cls, css):
        """What hides the strip: it is always shown now (issue #8), empty or not."""
        strip = [(s, d) for s, d in CssRules.rules(css) if cls.STRIP.search(CssRules.subject(s))]
        bad = []
        if any(d.get("visibility") == "hidden" for _, d in strip):
            bad.append("the strip is hidden (visibility: hidden): it is always shown now (issue #8)")
        if any(d.get("display") == "none" for _, d in strip):
            bad.append("the strip is taken out of the layout (display: none): it is always shown now (issue #8)")
        return bad

    @classmethod
    def flush_problems(cls, css):
        """What keeps the strip from standing in the flow under the columns, flush with the board's foot."""
        board, strip = {}, {}
        for selector, declarations in CssRules.rules(css):
            if selector == ".pb":
                board.update(declarations)
            elif selector == ".pb-dock":
                strip.update(declarations)
        padding = CssRules.sides(board.get("padding", ""))
        margin = CssRules.sides(strip.get("margin", ""))
        if padding is None:
            return ["the board's padding (.pb) is not in px: its foot cannot be measured"]
        if margin is None:
            return ["the strip's margin (.pb-dock) is not in px: its place under the columns cannot be measured"]
        bad = []
        if padding[2] != 0:
            bad.append(f"the strip floats off the board's foot: the board keeps {padding[2]:g}px of padding under it")
        if margin[0] != 0:
            bad.append(f"the strip does not stand in the flow under the columns: its top margin is {margin[0]:g}px, not 0 (a pull over the columns is the old overlay, issue #8)")
        if margin[2] != 0:
            bad.append("the strip does not end where the board does: its bottom margin is not 0")
        return bad

    @classmethod
    def route_problems(cls, css):
        """What lets a label of the strip's path wrap or run over: no width of its own, no nowrap, no ellipsis."""
        grid, label = {}, {}
        for selector, declarations in CssRules.rules(css):
            if selector == ".pb-route":
                grid.update(declarations)
            elif selector == ".pb-route dt":
                label.update(declarations)
        bad = []
        if not grid.get("grid-template-columns", "").startswith("fit-content("):
            bad.append("the labels' column does not follow its longest label: grid-template-columns is not fit-content(...)")
        if label.get("white-space") != "nowrap":
            bad.append("a label may wrap into two lines: no white-space: nowrap on .pb-route dt")
        if label.get("overflow") != "hidden" or label.get("text-overflow") != "ellipsis":
            bad.append("a label too long for its column is not cut with an ellipsis")
        return bad

    @classmethod
    def fit_problems(cls, css):
        """What lets the strip squash what it holds, or the columns reserve the strip's height again (the overlay)."""
        lines, column, strip = {}, {}, {}
        for selector, declarations in CssRules.rules(css):
            if selector == ".pb-dock-id > *":
                lines.update(declarations)
            elif selector == ".pb-col":
                column.update(declarations)
            elif selector == ".pb-dock":
                strip.update(declarations)
        bad = []
        if lines.get("flex-shrink") != "0":
            bad.append("the lines of the strip's left column may shrink: no flex-shrink: 0 on .pb-dock-id > *")
        foot, height = CssRules.px(column.get("--pb-foot", "")), CssRules.px(strip.get("height", ""))
        if foot is None or height is None:
            bad.append("the room under the last card (--pb-foot of .pb-col) or the strip's height is not in px: they cannot be compared")
        elif foot >= height:
            bad.append(f"the columns reserve the strip's height again ({foot:g}px under the last card, the strip {height:g}px): the strip stands under them now, they need only their own room (issue #8)")
        return bad


    #: The strip's own parts, one inside another: what may stand in a box narrower than its words.
    PARTS = re.compile(r"\.pb-(dock|queue)(-[\w-]+)?$")

    @classmethod
    def column_problems(cls, css):
        """The grids of the strip that name no columns: such a column is never narrower than a line that does not break, a name, and takes every
        other line of the grid past the edge with it."""
        grids = {selector: declarations.get("grid-template-columns", "") for selector, declarations in CssRules.rules(css)
                 if declarations.get("display") == "grid" and "width" not in declarations and cls.PARTS.search(CssRules.subject(selector))}
        return [f"{selector} is as wide as its longest name asks for: its grid names no columns" for selector, columns in grids.items() if not columns]


GOOD = """/* the board */
.pb { position: relative; padding: 14px 20px 0; }
/* the strip: in the flow under the columns, always shown */
.pb-dock { position: sticky; left: 0; height: 156px; margin: 0 -20px; }
.pb-dock-id { display: flex; }
.pb:has(.pool-ladder.sorting) .pb-dock .pb-turn { display: none; }
.pb-dock-body { column-width: 230px; }"""


ROUTE = """.pb-route { display: grid; grid-template-columns: fit-content(96px) minmax(0, 1fr); column-gap: 8px; }
.pb-route > div { display: contents; }
.pb-route dt, .pb-route dd { height: 16px; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pb-route dt { color: gray; text-transform: uppercase; }
.pb-route dd { margin: 0; }"""


def test_route():
    print("колонка подписей пути в полосе — на своих образцах:")
    check(DockCss.route_problems(ROUTE) == [], "колонка по самой длинной подписи, подпись не переносится и режется многоточием — без замечаний")
    fixed = ROUTE.replace("grid-template-columns: fit-content(96px) minmax(0, 1fr);", "grid-template-columns: 58px minmax(0, 1fr);")
    check(DockCss.route_problems(fixed) == ["the labels' column does not follow its longest label: grid-template-columns is not fit-content(...)"],
          "negative: колонка в 58px — «ID (POOLS)» не поместится, названо")
    wraps = ROUTE.replace("white-space: nowrap;", "")
    check(DockCss.route_problems(wraps) == ["a label may wrap into two lines: no white-space: nowrap on .pb-route dt"],
          "negative: без nowrap подпись переносится на вторую строку, названо")
    cut = ROUTE.replace("text-overflow: ellipsis;", "")
    check(DockCss.route_problems(cut) == ["a label too long for its column is not cut with an ellipsis"],
          "negative: без многоточия длинная подпись режется молча, названо")
    other = ROUTE.replace(".pb-route dt, .pb-route dd {", ".pb-route dd {")
    check(len(DockCss.route_problems(other)) == 2, "negative: правило про подпись есть только у dd — nowrap и многоточие у dt не заданы, названы оба")


def test_the_rule():
    print("правило — на своих образцах:")
    check(DockCss.problems(GOOD) == [], "таблица, где полоса всегда в потоке под колонками и ничего не прячет, — без замечаний")
    hidden = GOOD + '\n.pb-dock[data-t-state="empty"] { visibility: hidden; transition-delay: .25s; }'
    check(DockCss.problems(hidden) == ["the strip is hidden (visibility: hidden): it is always shown now (issue #8)"],
          "negative: прежнее правило прячет пустую полосу — названо, что теперь она всегда видна")
    shown = GOOD + '\n.pb-dock { visibility: hidden; }'
    check(DockCss.problems(shown) == ["the strip is hidden (visibility: hidden): it is always shown now (issue #8)"],
          "negative: visibility: hidden на самой полосе — названо")
    gone = GOOD.replace("position: sticky; left: 0;", "display: none;")
    check(DockCss.problems(gone) == ["the strip is taken out of the layout (display: none): it is always shown now (issue #8)"],
          "negative: display: none на полосе — названо (доска меняет высоту)")
    check(DockCss.problems(GOOD) == [], "правило про то, что стоит внутри полосы (.pb-dock .pb-turn), — не про полосу: display: none там не в счёт")


def test_flush():
    print("the strip in the flow under the columns, flush with the foot of the board — on samples of its own:")
    check(DockCss.flush_problems(GOOD) == [], "the board keeps no padding at its foot and the strip stands in the flow (top margin 0) — no remarks")
    floating = GOOD.replace("padding: 14px 20px 0;", "padding: 14px 20px 28px;")
    check(DockCss.flush_problems(floating) == ["the strip floats off the board's foot: the board keeps 28px of padding under it"],
          "negative: 28px of padding at the board's foot — the strip floats above the edge, named")
    overlay = GOOD.replace("margin: 0 -20px;", "margin: -156px -20px 0;")
    check(DockCss.flush_problems(overlay) == ["the strip does not stand in the flow under the columns: its top margin is -156px, not 0 (a pull over the columns is the old overlay, issue #8)"],
          "negative: the old pull over the columns' foot — the overlay that cut cards, named")
    gap = GOOD.replace("margin: 0 -20px;", "margin: 12px -20px 0;")
    check(DockCss.flush_problems(gap) == ["the strip does not stand in the flow under the columns: its top margin is 12px, not 0 (a pull over the columns is the old overlay, issue #8)"],
          "negative: a positive top margin — a gap between the columns and the strip, named")
    lifted = GOOD.replace("margin: 0 -20px;", "margin: 0 -20px 12px;")
    check(DockCss.flush_problems(lifted) == ["the strip does not end where the board does: its bottom margin is not 0"],
          "negative: a margin under the strip — it ends above the board's edge, named")
    emsize = GOOD.replace("padding: 14px 20px 0;", "padding: 14px 20px 2em;")
    check(DockCss.flush_problems(emsize) == ["the board's padding (.pb) is not in px: its foot cannot be measured"],
          "a padding not in px is said so, not guessed")
    automargin = GOOD.replace("margin: 0 -20px;", "margin: auto -20px;")
    check(DockCss.flush_problems(automargin) == ["the strip's margin (.pb-dock) is not in px: its place under the columns cannot be measured"],
          "a margin not in px is said so, not guessed")
    check(CssRules.sides("12px -20px -28px") == [12.0, -20.0, -28.0, -20.0] and CssRules.sides("4px 8px") == [4.0, 8.0, 4.0, 8.0],
          "сокращённая запись: три значения и два раскладываются на четыре стороны")


FIT = """.pb-col { --pb-col-room: 14px; --pb-foot: 14px; }
.pb-dock { position: sticky; height: 188px; margin: 0 -20px; }
.pb-dock-id { display: flex; flex-direction: column; }
.pb-dock-id > * { flex-shrink: 0; }"""


def test_fit():
    print("полоса не сжимает то, что в ней, а колонки не резервируют её высоту, — на своих образцах:")
    check(DockCss.fit_problems(FIT) == [], "строки левой колонки держат высоту, место под последней карточкой — только своя комната колонок — без замечаний")
    squashed = FIT.replace(".pb-dock-id > * { flex-shrink: 0; }", "")
    check(DockCss.fit_problems(squashed) == ["the lines of the strip's left column may shrink: no flex-shrink: 0 on .pb-dock-id > *"],
          "negative: без правила строки сжимаются (имя и машина — в несколько пикселей), названо")
    shrinks = FIT.replace("flex-shrink: 0;", "flex-shrink: 1;")
    check(len(DockCss.fit_problems(shrinks)) == 1, "negative: flex-shrink: 1 — то же, названо")
    reserve = FIT.replace("--pb-foot: 14px;", "--pb-foot: 204px;")
    check(DockCss.fit_problems(reserve) == ["the columns reserve the strip's height again (204px under the last card, the strip 188px): the strip stands under them now, they need only their own room (issue #8)"],
          "negative: колонки снова резервируют высоту полосы (прежний оверлей), названо")
    em = FIT.replace("--pb-foot: 14px;", "--pb-foot: 12em;")
    check(DockCss.fit_problems(em) == ["the room under the last card (--pb-foot of .pb-col) or the strip's height is not in px: they cannot be compared"],
          "место не в px — сказано, а не угадано")


COLUMNS = """.pb-dock-cell { display: grid; grid-template-columns: minmax(0, 1fr); gap: 7px; }
.pb-dock-body > .pb-queue-wrap { display: grid; grid-template-columns: minmax(0, 1fr) 340px; }
.pb-queue-pos { display: grid; width: 18px; }
.pb-cloud { display: grid; }
.pb-dock-line { display: flex; }"""


def test_columns():
    print("столбцы сеток полосы — на своих образцах:")
    check(DockCss.column_problems(COLUMNS) == [], "у каждой сетки полосы столбцы названы; кружок своей ширины, сетка вне полосы и строка без сетки — без замечаний")
    wide = COLUMNS.replace(" grid-template-columns: minmax(0, 1fr);", "")
    check(DockCss.column_problems(wide) == [".pb-dock-cell is as wide as its longest name asks for: its grid names no columns"],
          "negative: без столбцов сетка шире своего места, названо")


def test_the_board():
    print("доска (static/css/pool-board.css):")
    css = CSS.read_text(encoding="utf-8")
    bad = DockCss.problems(css)
    check(bad == [], "полоса всегда видна, ничто её не прячет" + (f" — {'; '.join(bad)}" if bad else ""))
    flush = DockCss.flush_problems(css)
    check(flush == [], "полоса в потоке под колонками, вровень с низом доски" + (f" — {'; '.join(flush)}" if flush else ""))
    route = DockCss.route_problems(css)
    check(route == [], "подписи пути в полосе в одну строку, колонка по самой длинной" + (f" — {'; '.join(route)}" if route else ""))
    fit = DockCss.fit_problems(css)
    check(fit == [], "строки полосы держат высоту, колонки не резервируют высоту полосы" + (f" — {'; '.join(fit)}" if fit else ""))
    columns = DockCss.column_problems(css)
    check(columns == [], "сетки полосы не шире своего места" + (f" — {'; '.join(columns)}" if columns else ""))


for fn in (test_the_rule, test_flush, test_route, test_fit, test_columns, test_the_board):
    fn()

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail:
        print("  - " + m)
    sys.exit(1)
print("routing strip css snapshot holds")