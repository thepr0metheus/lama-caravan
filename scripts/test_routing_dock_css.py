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

And a strip too narrow for two of its columns in which an account's limits still flow in columns (issue #772): the second limit stood past the
window's edge, and nothing scrolled to it — on a phone, and with the limits named in Russian on a larger one too.

And a window with no room for one column of details beside the name, a phone, in which they still stand beside it (issue #772): the limits of an
account stood in 17 to 37px, their words cut. There the details stand under the name, over the whole width, and the strip scrolls.

And the three documents that tell of the strip (issue #787): none says that it hides, and each says what it shows with nothing pointed at.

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


    #: The limits of an account in the strip, the one part of it that flows on into the next column.
    LEVELS = ".pb-dock-body > .pb-dock-levels"

    @classmethod
    def narrow_problems(cls, css):
        """What stands past the window's edge where the strip has room for one of its columns alone."""
        rest, blocks = CssRules.split(css, "container")
        body = {}
        for selector, declarations in CssRules.rules(CssRules.split(rest)[0]):  # what a phone's window says of it is not its place at rest
            if selector == ".pb-dock-body":
                body.update(declarations)
        column, gap = CssRules.px(body.get("column-width", "")), CssRules.px(body.get("column-gap", ""))
        if column is None or gap is None:
            return ["the strip's columns (column-width, column-gap of .pb-dock-body) are not in px: where the second one has no room cannot be measured"]
        room, held, levels = 2 * column + gap, 0, {}
        for query, text in blocks:
            narrow = re.fullmatch(r"pb-dock-body \(max-width: (\d+)px\)", query)
            said = {name: value for selector, declarations in CssRules.rules(text) if selector == cls.LEVELS for name, value in declarations.items()}
            if narrow and said:
                held, levels = int(narrow.group(1)), said
        if held < room - 1:
            return [f"an account's limits flow into a second column where the strip is narrower than {room:g}px: it stands past the window's edge"]
        bad = []
        if levels.get("column-span") != "all":
            bad.append("the limits of a narrow strip still flow in its columns: no column-span: all")
        if levels.get("max-height") != "100%" or "auto" not in (levels.get("overflow", ""), levels.get("overflow-y", "")):
            bad.append("the limits of a narrow strip do not scroll in it: no max-height: 100% with overflow: auto")
        return bad

    @classmethod
    def phone_problems(cls, css):
        """What leaves the details a strip beside the name in a window with no room there for one column of them."""
        rest, blocks = CssRules.split(css)
        said = {".pb-dock-id": {}, ".pb-dock-body": {}}
        for selector, declarations in CssRules.rules(rest):
            if selector in said:
                said[selector].update(declarations)
        body = said[".pb-dock-body"]
        lengths = [CssRules.px(said[".pb-dock-id"].get("width", "")), CssRules.px(body.get("column-width", "")), CssRules.px(body.get("border-left", "").split(" ")[0])]
        sides = CssRules.sides(body.get("padding", ""))
        if None in lengths or sides is None:
            return ["the name's width or the details' column, edge and padding (.pb-dock-id, .pb-dock-body) are not in px: where a column has no room beside the name cannot be measured"]
        room, held, parts = sum(lengths) + sides[1] + sides[3], 0, {}
        for query, text in blocks:
            window = re.fullmatch(r"\(max-width: (\d+)px\)", query)
            stands = {}
            for selector, declarations in CssRules.rules(text):
                stands.setdefault(selector, {}).update(declarations)
            if window and stands.get(".pb-dock-in", {}).get("flex-direction") == "column":
                held, parts = int(window.group(1)), stands
        if held < room - 1:
            return [f"the details stand beside the name in a window narrower than {room:g}px, where not one column of them has room"]
        bad = []
        if parts[".pb-dock-in"].get("overflow-y") != "auto":
            bad.append("the details under the name are cut by the strip's foot: no overflow-y: auto on .pb-dock-in")
        if parts.get(".pb-dock-body", {}).get("height") != "auto":
            bad.append("the details under the name keep the strip's height: no height: auto on .pb-dock-body")
        if parts.get(".pb-dock-id", {}).get("display") != "contents" or not all(parts.get(late, {}).get("order") == "1" for late in (".pb-route", ".pb-dock-foot")):
            bad.append("the route and the foot stand between the name and the details: no display: contents on .pb-dock-id with order: 1 on both")
        return bad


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


NARROW = """.pb-dock-body { flex: 1; container: pb-dock-body / inline-size; column-width: 230px; column-gap: 24px; overflow: hidden; }
.pb-dock-body > .pb-dock-levels { min-width: 0; break-inside: auto; }
@container pb-dock-body (max-width: 483px) {
  .pb-dock-body > .pb-dock-levels { column-span: all; max-height: 100%; overflow: auto; }
}
@container pb-dock-body (max-width: 640px) { .pb-dock-side { margin: 0; } }"""


def test_narrow():
    print("лимиты учётной записи в узкой полосе — на своих образцах:")
    check(DockCss.narrow_problems(NARROW) == [], "второй колонке места нет — лимиты стоят в одной и прокручиваются — без замечаний")
    past = ["an account's limits flow into a second column where the strip is narrower than 484px: it stands past the window's edge"]
    check(DockCss.narrow_problems(NARROW.split("@container")[0]) == past, "negative: правила для узкой полосы нет — второй лимит за краем окна, названо")
    check(DockCss.narrow_problems(NARROW.replace("(max-width: 483px)", "(max-width: 400px)")) == past, "negative: правило начинается позже, чем кончается место, — названо")
    check(DockCss.narrow_problems(NARROW.replace("pb-dock-body (max-width: 483px)", "pb-steps (max-width: 483px)")) == past, "negative: ширина другой коробки — не в счёт")
    check(DockCss.narrow_problems(NARROW.replace("column-span: all; ", "")) == ["the limits of a narrow strip still flow in its columns: no column-span: all"],
          "negative: лимиты всё ещё текут по колонкам — названо")
    for lost in ("max-height: 100%; ", "overflow: auto; "):
        check(DockCss.narrow_problems(NARROW.replace("max-height: 100%; overflow: auto; }", "max-height: 100%; overflow: auto; }".replace(lost, "")))
              == ["the limits of a narrow strip do not scroll in it: no max-height: 100% with overflow: auto"], f"negative: без «{lost.strip()}» прокрутки нет — названо")
    check(DockCss.narrow_problems(NARROW.replace("column-width: 230px;", "column-width: 20em;"))
          == ["the strip's columns (column-width, column-gap of .pb-dock-body) are not in px: where the second one has no room cannot be measured"], "ширина колонки не в px — сказано, а не угадано")


PHONE = """.pb-dock-in { display: flex; flex: 1; min-height: 0; }
.pb-dock-id { flex: none; display: flex; width: 290px; padding: 12px 16px; }
.pb-dock-body { flex: 1; height: 100%; padding: 12px 16px 0; border-left: 1px solid gray; column-width: 230px; }
@media (max-width: 552px) {
  .pb-dock-in { flex-direction: column; padding: 12px 16px; overflow-y: auto; }
  .pb-dock-id { display: contents; }
  .pb-dock-body { flex: none; height: auto; }
  .pb-route, .pb-dock-foot { order: 1; }
}"""


def test_phone():
    print("подробности под именем там, где рядом с ним места нет, — на своих образцах:")
    check(DockCss.phone_problems(PHONE) == [], "в окне уже 553px подробности стоят под именем, полоса прокручивается — без замечаний")
    beside = ["the details stand beside the name in a window narrower than 553px, where not one column of them has room"]
    check(DockCss.phone_problems(PHONE.split("@media")[0]) == beside, "negative: правила для узкого окна нет — лимиты в полосе 17–37px, названо")
    check(DockCss.phone_problems(PHONE.replace("552px", "480px")) == beside, "negative: правило начинается позже, чем кончается место, — названо")
    check(DockCss.phone_problems(PHONE.replace("flex-direction: column; ", "")) == beside, "negative: правило есть, а части всё ещё стоят рядом — названо")
    check(DockCss.phone_problems(PHONE.replace(" overflow-y: auto;", "")) == ["the details under the name are cut by the strip's foot: no overflow-y: auto on .pb-dock-in"],
          "negative: без прокрутки низ полосы режет подробности — названо")
    check(DockCss.phone_problems(PHONE.replace("flex: none; height: auto;", "flex: none;")) == ["the details under the name keep the strip's height: no height: auto on .pb-dock-body"],
          "negative: подробности высотой с полосу — названо")
    between = ["the route and the foot stand between the name and the details: no display: contents on .pb-dock-id with order: 1 on both"]
    for lost in (".pb-dock-id { display: contents; }", ".pb-route, ", ", .pb-dock-foot"):
        check(DockCss.phone_problems(PHONE.replace(lost, "")) == between, f"negative: без «{lost.strip(', ')}» путь или подсказка раньше подробностей — названо")
    check(DockCss.phone_problems(PHONE.replace("width: 290px;", "width: 20em;")) == ["the name's width or the details' column, edge and padding (.pb-dock-id, .pb-dock-body) are not in px: "
          "where a column has no room beside the name cannot be measured"], "ширина имени не в px — сказано, а не угадано")


class DockDocs:
    """What the documents tell of the strip: it stands under the columns all the time, and with nothing pointed at it has words of its own (issue #787: the README and
    docs/operations.md went on telling of a strip that hides, six weeks after it stopped hiding)."""

    TOLD = ("README.md", "docs/operations.md", "docs/pools.md")
    EMPTY = re.compile(r"with nothing pointed at\b[^.]*\bwhat to do and what the marks of the page mean", re.I)

    @classmethod
    def problems(cls, text):
        sentences = re.split(r"(?<=[.!?])\s+", " ".join(text.split()))
        hides = [s for s in sentences if re.search(r"\b(strip|panel)\b", s) and re.search(r"\bpinned\b", s) and re.search(r"\bhid(den|es?)\b", s)]
        bad = [f"the strip is said to hide: «{one}»" for one in hides]
        return bad if any(map(cls.EMPTY.search, sentences)) else [*bad, "nothing says what the strip shows with nothing pointed at"]


def test_the_documents():
    print("документы о полосе:")
    said = "And a strip under them says the details of the card\nthe pointer is on or a click pinned; with nothing pointed at it says what to do and what\nthe marks of the page mean. The next one."
    check(DockDocs.problems(said) == [], "полоса есть всегда, и сказано, что она показывает без карточки — без замечаний, и через перенос строки")
    old = "And a strip under them says the details of the card the pointer is on or a click pinned (hidden\nwhile there is none). The next one."
    check(DockDocs.problems(old) == ["the strip is said to hide: «And a strip under them says the details of the card the pointer is on or a click pinned (hidden while there is none).»",
                                     "nothing says what the strip shows with nothing pointed at"], "negative: «hidden while there is none» — названо")
    check(DockDocs.problems("A window is hidden. A strip says a card that is pinned.") == ["nothing says what the strip shows with nothing pointed at"], "negative: чужое «hidden» — не про полосу, а о пустой полосе ни слова")
    for path in DockDocs.TOLD:
        bad = DockDocs.problems((ROOT / path).read_text(encoding="utf-8"))
        check(bad == [], f"{path}: полоса видна всегда" + (f" — {'; '.join(bad)}" if bad else ""))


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
    narrow = DockCss.narrow_problems(css)
    check(narrow == [], "лимиты учётной записи прокручиваются там, где второй колонке нет места" + (f" — {'; '.join(narrow)}" if narrow else ""))
    phone = DockCss.phone_problems(css)
    check(phone == [], "подробности стоят под именем там, где рядом с ним нет места ни одной их колонке" + (f" — {'; '.join(phone)}" if phone else ""))


for fn in (test_the_rule, test_flush, test_route, test_fit, test_columns, test_narrow, test_phone, test_the_board, test_the_documents):
    fn()

print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail:
        print("  - " + m)
    sys.exit(1)
print("routing strip css snapshot holds")