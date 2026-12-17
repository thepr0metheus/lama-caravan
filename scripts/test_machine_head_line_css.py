#!/usr/bin/env python3
"""Value snapshot: a machine's head is one line wherever the panes stand side by side, and its parts give way in an order (issue #117).

The owner, 2026-11-15 (a screenshot of a machine's page): «Вторую строку вообще не надо. Пусть ужмутся, чтобы помещаться в одну».
The head held the name and the facts, the legend with all the cards' totals, what the machine does now with its cells in error (#95) or
the one on its way (#97), the hardware map's link (#109) and the "⋯"; with the link it went onto a second line — «Assemblies running: 1 of
51 · Hardware map · ⋯» under the rest — and short of room it put the facts under the name (1241–1394 px) and the legend on a line of its own
(under 1241). The link went to the bar of the page (header-machines.js); what holds the line is static/css/machine.css, read here by value
(scripts/_css_rules.py; a browser is not in CI), where the window is wide enough for the panes, from 1101 px:

  - the head never wraps (flex-wrap: nowrap), and no block that reaches those widths breaks it: no facts under the name, no legend on a
    line of its own, no wrapping head;
  - the board's icons keep their room at the head's right end (padding-right), the head's content never under them;
  - the passport gives way first, and alone while it can: its share of a shortfall (flex-shrink) outweighs the tools' so far that the status
    loses no pixel while the facts have one; it is never narrower than the name and the facts' stub (min-width: auto, the name's column its
    whole width — max-content — and the facts' column minmax(<a stub>, max-content)); an old scout's chip stands beside the name, not under it;
  - what is cut is cut with an ellipsis on its line, never wrapped: the name (past a cap of its own, in vw), the facts, the status' words;
    the age of a silent machine stays whole beside its words;
  - the legend and the totals are not cut (min-width: auto); the legend's words go across 1101–1564 px, their marks staying;
  - the tools give way in the status alone: their grid's first column (the status) is minmax(0, max-content), the others — the count of cells
    in error and the "⋯" — max-content;
  - the gaps narrow with the window: clamp()s of vw, wider at 1956 px than at 1600 and at 1280.

Each claim has a positive and a negative pin. The line itself was measured on a stand at 1956, 1600, 1280 and 1101 px CSS width, English and
Russian, in the widest states — a production name and facts, 51 assemblies with three in error, one on its way under a long name, several on
their way, a machine waiting for its first report, a 31-letter name with an old scout's chip: 51 px high and one line in every one
(changelog.d/2026-11-15-hardware-icon-head-one-line.md). What it cuts, it says whole in the hover: scripts/test_js_machine_head.py and
scripts/test_js_ui_parts.py pin those.

Run: python3 scripts/test_machine_head_line_css.py
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def declared(css, selector):
    """Every declaration of every rule whose selector is exactly this one, the later one over the earlier."""
    merged = {}
    for sel, decl in CssRules.rules(css):
        if sel == selector:
            merged.update(decl)
    return merged


class MediaRange:
    """The widths a media query holds, read from its min-width and max-width: one (low, high) per alternative, high None for no end. A query
    that names no width holds every width."""

    BOUND = re.compile(r"\((min|max)-width:\s*([\d.]+)px\)")

    @classmethod
    def ranges(cls, query):
        out = []
        for alternative in query.split(","):
            low, high = 0.0, None
            for side, px in cls.BOUND.findall(alternative):
                if side == "min":
                    low = float(px)
                else:
                    high = float(px)
            out.append((low, high))
        return out

    @classmethod
    def reaches(cls, query, width):
        """Whether the query holds some width from `width` up."""
        return any(high is None or high >= width for _low, high in cls.ranges(query))

    @classmethod
    def covers(cls, query, low, high):
        """Whether one alternative of the query holds every width from `low` to `high`."""
        return any(a <= low and (b is None or b >= high) for a, b in cls.ranges(query))


class MachineHeadLine:
    WIDE = "(min-width: 1101px)"
    FROM = 1101
    #: The widths the line was measured at, widest first.
    WIDTHS = (1956, 1600, 1280)
    CLAMP = re.compile(r"clamp\(\s*([\d.]+)px\s*,\s*([\d.]+)vw\s*(?:([+-])\s*([\d.]+)px)?\s*,\s*([\d.]+)px\s*\)")

    @classmethod
    def clamp(cls, value, width):
        """A clamp(Apx, Bvw ± Cpx, Dpx) at a window `width` px wide; None for a value that is no such clamp."""
        found = cls.CLAMP.fullmatch((value or "").strip())
        if not found:
            return None
        low, vw, sign, px, high = found.groups()
        middle = float(vw) * width / 100 + (float(px) if px else 0.0) * (-1 if sign == "-" else 1)
        return max(float(low), min(middle, float(high)))

    @staticmethod
    def shrink(flex):
        """The flex-shrink a `flex` shorthand says: `0 1000 auto` → 1000, `none` → 0, one number → 1; none written → 1."""
        parts = (flex or "").split()
        if parts == ["none"]:
            return 0.0
        numbers = [float(p) for p in parts if re.fullmatch(r"[\d.]+", p)]
        return numbers[1] if len(numbers) >= 2 else 1.0

    @classmethod
    def problems(cls, css):
        rest, blocks = CssRules.split(css)
        wide = "\n".join(text for query, text in blocks if query == cls.WIDE)

        def at_rest_and_wide(sel):
            return {**declared(rest, sel), **declared(wide, sel)}

        bad = []
        head = declared(wide, ".machine-page .ui-win-head")
        # one line, and nothing reaching the wide page breaks it
        if head.get("flex-wrap") != "nowrap":
            bad.append("the head wraps onto a second line where the panes stand side by side: .machine-page .ui-win-head needs flex-wrap: nowrap "
                       "from 1101 px (issue #117)")
        for query, text in blocks:
            if not MediaRange.reaches(query, cls.FROM):
                continue
            for sel, decl in CssRules.rules(text):
                if sel.endswith(".ui-win-title-row") and decl.get("flex-direction") == "column":
                    bad.append(f"the facts go under the name at ({query}): a second line of the head")
                if sel == ".machine-head-key" and (decl.get("width") == "100%" or "order" in decl):
                    bad.append(f"the legend goes onto a line of its own at ({query}): a second line of the head")
                if sel.endswith(".ui-win-head") and decl.get("flex-wrap") == "wrap":
                    bad.append(f"the head wraps at ({query})")
        pad = CssRules.px(head.get("padding-right", ""))
        if pad is None or pad < 200:
            bad.append("the board's icons have no room of their own at the head's right end: .machine-page .ui-win-head needs a padding-right in "
                       "px as wide as they are (the head's content would run under them)")
        # the passport gives way first, down to the name and the facts' stub
        passport = declared(wide, ".machine-page .ui-win-id")
        tools = at_rest_and_wide(".machine-tools")
        if cls.shrink(passport.get("flex")) < 1000 * max(cls.shrink(tools.get("flex")), 1.0):
            bad.append("the status' words lose pixels while the facts still have some: the passport's flex-shrink must outweigh the tools' a "
                       "thousandfold and more (.machine-page .ui-win-id)")
        if passport.get("min-width") != "auto":
            bad.append("the passport may be narrower than the name and the facts' stub: .machine-page .ui-win-id needs min-width: auto, its least "
                       "being the name, the stub and an old scout's chip")
        if passport.get("flex-direction") != "row":
            bad.append("an old scout's chip stands under the name, a second line: the passport must be a row (flex-direction: row)")
        row = declared(wide, ".machine-page .ui-win-title-row")
        if row.get("display") != "grid" or row.get("grid-template-columns") != "max-content":
            bad.append("the name's column is not its whole width: the title row must be a grid whose first column is max-content (an auto column "
                       "of a box that clips starts from nothing, and the name was cut as much as the facts)")
        stub = re.fullmatch(r"minmax\(([\d.]+)(?:em|px), max-content\)", row.get("grid-auto-columns", ""))
        if not stub or float(stub.group(1)) <= 0:
            bad.append("the facts' column gives way to nothing, and their hover then has nothing to stand on: the title row needs "
                       "grid-auto-columns: minmax(<a stub>, max-content)")
        # what is cut is cut on its line, with an ellipsis
        for sel, what in ((".machine-page .ui-win-title", "the name"), (".machine-page .ui-win-facts", "the facts"),
                          (".machine-tools .ui-band-title", "the status' words")):
            got = at_rest_and_wide(sel)
            if got.get("overflow") != "hidden" or got.get("text-overflow") != "ellipsis" or got.get("white-space") != "nowrap":
                bad.append(f"{what} wrap or run past their room instead of ending in an ellipsis: {sel} needs overflow: hidden, "
                           f"text-overflow: ellipsis and white-space: nowrap")
        if not declared(wide, ".machine-page .ui-win-title").get("max-width", "").endswith("vw"):
            bad.append("the name has no cap of its own, and a long one pushes the rest off the line: .machine-page .ui-win-title needs a "
                       "max-width in vw")
        sub = declared(wide, ".machine-tools .ui-band-sub")
        if sub.get("flex") != "none" or sub.get("white-space") != "nowrap":
            bad.append("a silent machine's age breaks onto lines beside its words: .machine-tools .ui-band-sub needs flex: none and "
                       "white-space: nowrap")
        # what is never cut
        if declared(wide, ".machine-head-key").get("min-width") != "auto":
            bad.append("the cards' totals may be cut: .machine-head-key needs min-width: auto — figures are not cut")
        if (tools.get("display") != "grid" or tools.get("grid-template-columns") != "minmax(0, max-content)"
                or tools.get("grid-auto-columns") != "max-content"):
            bad.append("the tools do not give way in the status alone: .machine-tools needs a grid whose first column — the status — is "
                       "minmax(0, max-content), and the rest — the count of cells in error, the ⋯ — max-content")
        # the gaps narrow with the window
        for var in ("--head-gap", "--head-gap-in"):
            at = [cls.clamp(head.get(var, ""), width) for width in cls.WIDTHS]
            if None in at or not at[0] > at[-1] > 0 or at != sorted(at, reverse=True):
                bad.append(f"the gaps do not narrow with the window: {var} must be a clamp() of vw, wider at 1956 px than at 1600 and 1280 "
                           f"(got {at})")
        if head.get("column-gap") != "var(--head-gap)":
            bad.append("the head's own gap is not the one that narrows: .machine-page .ui-win-head needs column-gap: var(--head-gap)")
        # the legend's words go where the head has no room for them
        hidden = [query for query, text in blocks for sel, decl in CssRules.rules(text) if sel == ".machine-map-word" and decl.get("display") == "none"]
        if not any(MediaRange.covers(query, cls.FROM, 1564) for query in hidden):
            bad.append("the legend's words stand somewhere in 1101–1564 px, where the head has no room for them; their marks say them in their hover")
        return bad


GOOD = """.machine-page .ui-win-head { align-items: center; flex-wrap: wrap; gap: var(--ui-s2) 20px; padding: 8px 24px; }
.machine-page .ui-win-id { flex: 0 1 auto; min-width: 0; }
.machine-head-key { display: inline-flex; gap: var(--ui-s3); flex: 0 1 auto; min-width: 0; margin-inline: auto; white-space: nowrap; }
.machine-tools { display: flex; align-items: center; gap: var(--ui-s3); flex-wrap: wrap; margin-left: auto; }
@media (min-width: 1101px) {
  .machine-page .ui-win-head { --head-gap: clamp(8px, 1.5vw - 9px, 20px); --head-gap-in: clamp(6px, 0.75vw - 2px, 12px); flex-wrap: nowrap; column-gap: var(--head-gap); }
  .machine-page .ui-win-id { flex: 0 1000000 auto; min-width: auto; flex-direction: row; align-items: baseline; gap: var(--head-gap-in); }
  .machine-page .ui-win-title-row { display: grid; grid-auto-flow: column; grid-template-columns: max-content; grid-auto-columns: minmax(3em, max-content); }
  .machine-page .ui-win-title { max-width: 15vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .machine-page .ui-win-facts { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .machine-head-key { min-width: auto; gap: var(--head-gap-in); }
  .machine-tools { display: grid; grid-auto-flow: column; grid-template-columns: minmax(0, max-content); grid-auto-columns: max-content; }
  .machine-tools .ui-band-title { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .machine-tools .ui-band-sub { flex: none; white-space: nowrap; }
}
@media (min-width: 1101px) and (max-width: 1564px), (max-width: 600px) {
  .machine-map-word { display: none; }
}
@media (max-width: 1100px) {
  .machine-head-key { order: 3; width: 100%; margin-inline: 0; flex-wrap: wrap; }
}
.machine-tools .ui-band-title { white-space: nowrap; }
@media (min-width: 1101px) {
  .machine-page .ui-win-head { padding-right: 250px; }
}"""


def test_line():
    print("одна строка шапки машины — на своих образцах:")
    check(MachineHeadLine.problems(GOOD) == [], "строка не переносится, части уступают по порядку, обрезанное — многоточием, промежутки сужаются — замечаний нет")

    def named(old, new, *parts):
        assert old in GOOD, old
        got = MachineHeadLine.problems(GOOD.replace(old, new, 1))
        return len(got) >= 1 and all(any(part in line for line in got) for part in parts)

    def added(rule, *parts):
        got = MachineHeadLine.problems(GOOD + "\n" + rule)
        return len(got) >= 1 and all(any(part in line for line in got) for part in parts)

    check(named("flex-wrap: nowrap; column-gap", "flex-wrap: wrap; column-gap", "wraps onto a second line"),
          "negative: шапка переносится — вторая строка, названо (issue #117, сама жалоба)")
    check(added("@media (min-width: 1241px) and (max-width: 1394px) {\n  .machine-page .ui-win-title-row { flex-direction: column; align-items: flex-start; gap: 0; }\n}",
                "facts go under the name"),
          "negative: старое правило 1241–1394 px — факты под именем, вторая строка, — названо")
    check(added("@media (max-width: 1240px) {\n  .machine-head-key { order: 3; width: 100%; }\n}", "legend goes onto a line of its own"),
          "negative: старое правило «до 1240 px» — легенда своей строкой — названо; правило узкой страницы (до 1100 px) — нет")
    check(named("padding-right: 250px", "padding-right: 0", "icons have no room"),
          "negative: значкам доски справа места нет — содержимое шапки ушло бы под них, названо")
    check(named("flex: 0 1000000 auto", "flex: 0 1 auto", "lose pixels"),
          "negative: паспорт уступает наравне с полосой — слова статуса режутся, пока у фактов есть пиксели, названо")
    check(named("flex: 0 1000000 auto; min-width: auto", "flex: 0 1000000 auto; min-width: 0", "narrower than the name"),
          "negative: паспорт уже имени и огрызка фактов — названо")
    check(named("min-width: auto; flex-direction: row", "min-width: auto; flex-direction: column", "under the name"),
          "negative: метка старого скаута под именем — вторая строка, названо")
    check(named("grid-template-columns: max-content; grid-auto-columns", "grid-template-columns: auto; grid-auto-columns", "name's column"),
          "negative: колонка имени auto — имя режется наравне с фактами (так было на стенде), названо")
    check(named("minmax(3em, max-content)", "minmax(0, max-content)", "nothing to stand on"),
          "negative: факты сжимаются в ноль — их подсказке не на чем стоять, названо")
    check(named(".machine-page .ui-win-facts { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }",
                ".machine-page .ui-win-facts { min-width: 0; overflow: hidden; }", "the facts wrap"),
          "negative: факты без многоточия и переносятся — названо")
    check(named("max-width: 15vw; ", "", "no cap"), "negative: у имени нет своей ширины — длинное выталкивает остальное, названо")
    check(named(".machine-tools .ui-band-title { white-space: nowrap; }", ".machine-tools .ui-band-title { white-space: normal; }", "status' words wrap"),
          "negative: слова статуса переносятся — названо")
    check(named(".machine-tools .ui-band-sub { flex: none; white-space: nowrap; }", "", "age breaks"),
          "negative: возраст молчащей машины ломается на строки рядом со словами — названо")
    check(named(".machine-head-key { min-width: auto;", ".machine-head-key { min-width: 0;", "totals may be cut"),
          "negative: итоги всех карт могут обрезаться — названо")
    check(named("grid-auto-columns: max-content; }", "grid-auto-columns: minmax(0, max-content); }", "status alone"),
          "negative: «⋯» и счёт ошибок тоже уступают — режутся, названо")
    check(named(".machine-tools { display: grid;", ".machine-tools { display: flex;", "status alone"),
          "negative: инструменты снова flex с переносом — названо")
    check(named("--head-gap: clamp(8px, 1.5vw - 9px, 20px)", "--head-gap: 20px", "do not narrow"),
          "negative: промежутки постоянные — не сужаются с окном, названо")
    check(named("--head-gap-in: clamp(6px, 0.75vw - 2px, 12px)", "--head-gap-in: clamp(6px, 2vw, 4px)", "do not narrow"),
          "negative: clamp, который не уже на 1280, чем на 1956, — названо")
    check(named("(min-width: 1101px) and (max-width: 1564px)", "(min-width: 1241px) and (max-width: 1564px)", "1101–1564"),
          "negative: слова легенды стоят в 1101–1240 px, где места им нет, — названо")
    check(MediaRange.ranges("(min-width: 1101px) and (max-width: 1564px), (max-width: 600px)") == [(1101.0, 1564.0), (0.0, 600.0)]
          and MediaRange.reaches("(max-width: 1100px)", 1101) is False and MediaRange.reaches("(prefers-reduced-motion: reduce)", 1101) is True,
          "ширины запроса читаются по его min/max-width; негатив: «до 1100» широкую страницу не задевает, а запрос без ширины — задевает")
    print("шапка машины (static/css/machine.css):")
    real = MachineHeadLine.problems((ROOT / "static" / "css" / "machine.css").read_text(encoding="utf-8"))
    check(real == [], "одна строка от 1101 px: части уступают по порядку, обрезанное — многоточием, промежутки сужаются"
          + (f" — {'; '.join(real)}" if real else ""))


test_line()
print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail:
        print("  - " + m)
    sys.exit(1)
print("machine head line css snapshot holds")
