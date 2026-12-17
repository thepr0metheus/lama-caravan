#!/usr/bin/env python3
"""Value snapshot: the /quants page's stylesheet (issue #17, redrawn by issue #274).

The page that reads a quant's name aloud must look like the product, not a leaflet: a readable
column of cards on the theme's surface; the anatomy chips in the launch builder's quant colour
(the same thing a quant card is on the machine page), the digit dashed apart from the letters;
the low quants dim; the size bar in the quant colour; the owner's two cards side by side, folding
on a narrow window; the legend and the formats a token column beside a text column, narrower on
a phone; the legend's groups (issue #210) a head of their question over their rows with room
between the groups.

What issue #274 changed, and what holds here:
  - the list fits the width it is given (item 6: «таблица не влезает в узкий экран: её минимальная
    ширина 640 px, и на телефоне она уезжает за край»). The old sheet declared a `min-width: 640px`
    floor and put the table in an `overflow-x: auto` frame: on a 380 px page six names of forty-four
    stood behind a sideways scrollbar. Now the table has NO floor and NOTHING scrolls: five columns
    of shares of the page (fixed layout), long words broken inside their column, and the same shares
    re-balanced on a phone. A floor of px is what this defect is, so `min-width: 640px` is the negative.
  - one list, so a family is a row of its own (item 2: «список из 44 квантов напечатан дважды»):
    `.quants-family th` is the head that says once what every name of the family shares.
  - finding a name (item 3): `.quants-find` is a field one sees as a field, `.quants-fams` holds the
    family chips, and `.quants-nothing` says in words that nothing matches — an empty shelf drawn as
    a whole one is the defect this page has twice now.
  - the quality band's word is a chip of its band (item 5): a band's colour is a token of ui.css and
    this sheet only says which token it wears — scripts/test_quant_scale_css.py holds that to one rule
    per band. The scale of 44 chips and its steps are gone, and their styles with them.

Colours, font sizes and radii are tokens — check_ui_tokens.py holds the file to that; this snapshot
holds the page's own claims. Each claim has a negative.

Run: python3 scripts/test_quants_css.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CSS = ROOT / "static" / "css"
#: The five columns of the one list: the name, the bits, what the row adds, the size, the band.
COLUMNS = 5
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


def widths(css):
    """The five columns' declared widths as percent numbers, in the order of the table."""
    out = []
    for n in range(1, COLUMNS + 1):
        width = declared(css, f".quants-page thead th:nth-child({n})").get("width", "")
        out.append(float(width[:-1]) if width.endswith("%") else None)
    return out


class QuantsCss:
    @classmethod
    def problems(cls, css):
        bad = []
        rest, blocks = CssRules.split(css)
        page = declared(rest, ".quants-page")
        if page.get("max-width") != "1100px" or "auto" not in page.get("margin", ""):
            bad.append("the page is not a centred readable column: .quants-page lost max-width/margin")
        if "var(--ui-fs-body)" not in page.get("font", ""):
            bad.append("the page's text is not the body token: .quants-page font")
        sect = declared(rest, ".quants-sect")
        if sect.get("background") != "var(--ui-surface)" or "var(--ui-line)" not in sect.get("border", "") or sect.get("border-radius") != "var(--ui-r3)":
            bad.append("a section is not a card on the surface: .quants-sect lost its token border/radius/background")
        chip = declared(rest, ".quants-chip")
        if "var(--ui-build-quant)" not in chip.get("border", "") or "var(--ui-build-quant)" not in chip.get("background", ""):
            bad.append("the anatomy chips lost the quant's colour: .quants-chip border/background")
        if declared(rest, ".quants-chip strong").get("color") != "var(--ui-build-quant-ink)":
            bad.append("a chip's token is not written in the quant ink: .quants-chip strong")
        if declared(rest, ".quants-chip.is-digit").get("border-style") != "dashed":
            bad.append("the digit is not dashed apart from the letters: .quants-chip.is-digit")
        low = declared(rest, ".quants-row.is-low").get("opacity")
        if low is None or not (0 < float(low) < 1):
            bad.append("the low quants are not dim: .quants-row.is-low opacity")
        band = declared(rest, ".quants-band")
        if band.get("--band") != "var(--ui-muted)" or "var(--band)" not in band.get("border", ""):
            bad.append("a band's word is not a chip in its band's colour, or has no colour before it is a band: .quants-band --band / border")
        if band.get("border-radius") != "999px":
            bad.append("a band's word is not a pill beside the size: .quants-band border-radius")
        bar = declared(rest, ".quants-size-bar")
        if "var(--ui-build-quant)" not in bar.get("background", "") or bar.get("border-radius") != "999px":
            bad.append("the size bar lost the quant colour or its pill shape: .quants-size-bar")
        grid = declared(rest, ".quants-compare-grid")
        if grid.get("display") != "grid" or grid.get("grid-template-columns") != "repeat(auto-fit, minmax(260px, 1fr))":
            bad.append("the owner's two cards do not stand side by side and fold: .quants-compare-grid")

        # The list fits the width it is given (issue #274, item 6). `min-width: 640px` in a frame that
        # scrolls is the defect itself: on a phone it hides most of the list behind a sideways scrollbar.
        table = declared(rest, ".quants-page table")
        if table.get("min-width") != "0":
            bad.append(f"the table has a floor width again ({table.get('min-width')}) — a narrow page would hide the list behind a sideways scrollbar: .quants-page table min-width")
        if table.get("table-layout") != "fixed":
            bad.append("the columns are not shares of the page but whatever their content asks: .quants-page table table-layout")
        if declared(rest, ".quants-table-scroll").get("overflow-x"):
            bad.append("something beside the table scrolls sideways again — the list is not meant to scroll: .quants-table-scroll overflow-x")
        cells = declared(rest, ".quants-page th")
        if cells.get("overflow-wrap") != "anywhere":
            bad.append("a word longer than its column would widen the page instead of breaking: .quants-page th/td overflow-wrap")
        w = widths(rest)
        if any(x is None for x in w):
            bad.append(f"not every column of the list has a width of its own: {w}")
        elif all(x is not None for x in w) and abs(sum(w) - 100) > 0.01:
            bad.append(f"the five columns do not fill the page between them ({sum(w)}%): .quants-page thead th:nth-child widths")

        # A family is a row of its own: the head says once what all its names share (issue #274, item 2).
        fam = declared(rest, ".quants-family th")
        if fam.get("text-transform") != "uppercase" or not fam.get("letter-spacing"):
            bad.append("a family's head does not read as a head, so the shelf it opens is invisible: .quants-family th")
        if not fam.get("background"):
            bad.append("a family's head does not stand off the rows beneath it: .quants-family th background")

        # Finding a name (issue #274, item 3).
        field = declared(rest, ".quants-find-field input")
        if "var(--ui-line)" not in field.get("border", "") or field.get("background") != "var(--ui-well)":
            bad.append("the search is not a field one sees as a field: .quants-find-field input border/background")
        if "var(--ui-act-strong)" not in declared(rest, ".quants-find-field input:focus-visible").get("outline", ""):
            bad.append("the search shows no sign of being the field in focus: .quants-find-field input:focus-visible outline")
        fams = declared(rest, ".quants-fams")
        if fams.get("display") != "flex" or fams.get("flex-wrap") != "wrap":
            bad.append("the family chips cannot wrap onto a second line: .quants-fams")
        nothing = declared(rest, ".quants-nothing")
        if "dashed" not in nothing.get("border", ""):
            bad.append("a search that matched nothing is drawn like a whole list: .quants-nothing border")

        # What the Band column's words mean, one line under the table (issue #274, item 2: it used to be
        # a second list of all 44 names).
        bands = declared(rest, ".quants-bands")
        if bands.get("display") != "flex" or bands.get("flex-wrap") != "wrap":
            bad.append("the five bands' note cannot wrap onto a second line: .quants-bands")
        if declared(rest, ".quants-band-weights").get("font-variant-numeric") != "tabular-nums":
            bad.append("the bits of one band's range do not line up with another's: .quants-band-weights")

        # The legend and the formats (issue #17, grouped by issue #210).
        legend = declared(rest, ".quants-legend")
        if legend.get("display") != "grid" or legend.get("gap") != "var(--ui-s4)":
            bad.append("the legend's groups have no room between them: .quants-legend gap")
        if declared(rest, ".quants-legend-group").get("display") != "grid":
            bad.append("a legend group is not a block of its own rows: .quants-legend-group")
        head = declared(rest, ".quants-legend-head")
        if head.get("text-transform") != "uppercase" or not head.get("letter-spacing"):
            bad.append("a group's question is not written as a head, like the list's family head: .quants-legend-head")
        if declared(rest, ".quants-legend-row").get("grid-template-columns") != "64px minmax(0, 1fr)":
            bad.append("the legend is not a token column beside a text column: .quants-legend-row")
        if declared(rest, ".quants-format").get("grid-template-columns") != "84px minmax(0, 1fr)":
            bad.append("the formats are not a term column beside a text column: .quants-format")

        phone = [text for query, text in blocks if query == "(max-width: 760px)"]
        if not phone:
            bad.append("a narrow page has no rules of its own: the (max-width: 760px) block is gone")
        else:
            if declared(phone[0], ".quants-legend-row").get("grid-template-columns") != "56px minmax(0, 1fr)":
                bad.append("on a phone the token column does not narrow: the (max-width: 760px) block")
            if "var(--ui-s3)" not in declared(phone[0], ".quants-page").get("padding", ""):
                bad.append("on a phone the page keeps its wide padding and the table loses room: the (max-width: 760px) block")
            pw = widths(phone[0])
            if any(x is None for x in pw) or abs(sum(pw) - 100) > 0.01:
                bad.append(f"on a phone the five columns do not fill the page between them ({pw}): the (max-width: 760px) block")
            # Measured at 390 px: with the desktop's padding, the stacked size and var(--ui-fs-body) a row
            # stood 85 px and the list alone was 900 px longer than the same words need.
            phoneCells = declared(phone[0], ".quants-page th")
            if "var(--ui-s1)" not in phoneCells.get("padding", ""):
                bad.append("on a phone five columns pay for the wide gap between them and the words lose the room: the (max-width: 760px) block th/td padding")
            if phoneCells.get("font-size") != "var(--ui-fs-fact)":
                bad.append(f"on a phone the list is set in the body's size, not the fact's ({phoneCells.get('font-size')}): the (max-width: 760px) block th/td font-size")
            if declared(phone[0], ".quants-size").get("display") != "block":
                bad.append("on a phone the size still stands on two lines, a bar over its percent: the (max-width: 760px) block .quants-size")
        return bad


def main():
    css = (CSS / "quants.css").read_text(encoding="utf-8")
    real = QuantsCss.problems(css)
    check(real == [], "the /quants page is as issues #17 and #274 ask" + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase):
        if find not in css:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        return any(phrase in line for line in QuantsCss.problems(css.replace(find, replace, 1)))

    check(named(".quants-row.is-low { opacity: .62; }", ".quants-row.is-low { opacity: 1; }", "not dim"),
          "negative: the low quants shout like the rest — named")
    check(named("min-width: 0; table-layout: fixed;", "min-width: 640px; table-layout: fixed;", "floor width"),
          "negative: the 640 px floor of issue #274 is back — a phone would hide most of the list — named")
    check(named("min-width: 0; table-layout: fixed;", "min-width: 0;", "not shares of the page"),
          "negative: the columns take whatever their content asks — one long name crushes the rest — named")
    check(named(".quants-table-scroll { max-width: 100%;", ".quants-table-scroll { max-width: 100%; overflow-x: auto;", "scrolls sideways"),
          "negative: the list goes behind a sideways scrollbar again — named")
    check(named("border-bottom: 1px solid var(--ui-line); overflow-wrap: anywhere; }",
                "border-bottom: 1px solid var(--ui-line); }", "widen the page"),
          "negative: a long word would widen the page instead of breaking inside its column — named")
    check(named(".quants-page thead th:nth-child(2) { width: 11%; }", ".quants-page thead th:nth-child(2) { width: 30%; }", "do not fill the page"),
          "negative: the five columns no longer fill the page between them — named")
    check(named(".quants-family th { background: var(--ui-well); font: 600 var(--ui-fs-fact)/1.4 var(--ui-font); letter-spacing: .04em; text-transform: uppercase;",
                ".quants-family th { background: var(--ui-well); font: 600 var(--ui-fs-fact)/1.4 var(--ui-font);", "does not read as a head"),
          "negative: a family's head reads as one more row, so the shelf it opens is invisible — named")
    check(named("border: 1px solid color-mix(in srgb, var(--band) 55%, var(--ui-line)); border-radius: 999px;",
                "border: 1px solid var(--ui-line); border-radius: 999px;", "not a chip in its band's colour"),
          "negative: a band's word wears no colour of its band — named")
    check(named(".quants-find-field input:focus-visible { outline: 2px solid var(--ui-act-strong); outline-offset: 1px; }",
                ".quants-find-field input:focus-visible { outline: none; }", "no sign of being the field in focus"),
          "negative: the search gives no sign of focus — a field one cannot find is no field — named")
    check(named(".quants-fams { display: flex; flex-wrap: wrap;", ".quants-fams { display: flex; flex-wrap: nowrap;", "cannot wrap"),
          "negative: the family chips run off the page instead of wrapping — named")
    check(named(".quants-nothing { margin: var(--ui-s3) 0; padding: var(--ui-s3); border: 1px dashed var(--ui-line-strong);",
                ".quants-nothing { margin: var(--ui-s3) 0; padding: var(--ui-s3); border: 1px solid var(--ui-line-strong);", "like a whole list"),
          "negative: an empty search is drawn like a whole list again — named")
    check(named(".quants-bands { display: flex; flex-wrap: wrap;", ".quants-bands { display: flex; flex-wrap: nowrap;", "cannot wrap"),
          "negative: the five bands' note cannot wrap — named")
    check(named("grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));", "grid-template-columns: 1fr;", "side by side"),
          "negative: the comparison stacks even on a wide window — named")
    check(named(".quants-legend { display: grid; gap: var(--ui-s4); }", ".quants-legend { display: grid; gap: var(--ui-s2); }", "no room between them"),
          "negative: the legend's groups are glued into one flat list again, as before #210 — named")
    check(named(".quants-page { padding: 0 var(--ui-s3); }", ".quants-page { padding: 0 var(--ui-s4); }", "keeps its wide padding"),
          "negative: on a phone the page keeps its wide padding and the table loses room — named")
    check(named(".quants-page th, .quants-page td { padding: var(--ui-s2) var(--ui-s1);",
                ".quants-page th, .quants-page td { padding: var(--ui-s2) var(--ui-s2);", "wide gap between them"),
          "negative: on a phone five columns pay the wide gap again and the words wrap into three lines — named")
    check(named(".quants-page th, .quants-page td { padding: var(--ui-s2) var(--ui-s1); font-size: var(--ui-fs-fact); }",
                ".quants-page th, .quants-page td { padding: var(--ui-s2) var(--ui-s1); font-size: var(--ui-fs-body); }", "not the fact's"),
          "negative: on a phone the list is set in the body's size — every row pays for the wider letters — named")
    check(named("  .quants-size { display: block; }", "  .quants-size { display: grid; }", "stands on two lines"),
          "negative: on a phone the size stacks a bar over its percent again, a line taller — named")

    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m)
        return 1
    print("quants css OK: список влезает без пола и без бокового скролла, семейства и поиск на месте — значения и негативы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
