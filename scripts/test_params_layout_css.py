#!/usr/bin/env python3
"""Value snapshot: /params is a list at the left and the editor of one alias at the right (issue #649, the owner's mockup a5 of 2026-12-12).

The owner chose variant 2 of #493 on 2026-12-05 (issue #496) and with it retired the wide table's rules (#493, «Решение владельца», point 1):
issue #14 («заголовки должны быть закрепленные если вниз свайплю … и левые заголовки - все в полях одинаковой ширины надо») and issue #51.
Mockup a5 gave the two columns their widths: the list one third, the editor two thirds. What #14 asked for stays, in the layout that
replaced the table, and this snapshot holds it:

  - the list takes one third of the width and the editor two thirds (`minmax(0, 1fr) minmax(0, 2fr)`, so a long name never widens a column);
  - the list keeps its place while the editor scrolls (sticky under the bar), and scrolls by itself when it is longer than the window;
  - every row of the list is one height (28 px, the variant's row), whatever group it stands in;
  - the editor has one scroll, the page's: a row of tabs and a panel inside it have no scroll of their own;
  - the foot of the editor («Undo», «Save», «Delete») is pinned to the bottom of the window while the editor is longer than it (mockup a5):
    the review of the screen found them below the edge at 1440×900;
  - the page draws the looks of the quiet and the dangerous button again, because `.params-page button` of launch-settings.css is more specific
    than ui.css: «Remove E2» and «Delete alias» are red, not plain (the owner-proxy review of !1146);
  - a row gives the name room whatever stands beside it (issue #666: on the live caravan ten engine icons took the line and the name of
    «Context window» was 0 px wide, the label «system» out of the row): the name keeps a minimum width, the label never shrinks, the
    icons do not wrap and the ID has a width that suits its twelve characters, not more (the icons are capped at four places in params-list.js);
  - a narrow window stacks the list over the editor, and the list stops being pinned there.

Each claim has a positive and a negative pin. A browser is not in CI, so the stylesheet is read from its text (scripts/_css_rules.py).

Run: python3 scripts/test_params_layout_css.py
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


class ParamsLayout:
    @classmethod
    def problems(cls, css):
        rest, blocks = CssRules.split(css)
        bad = []
        layout = declared(rest, ".params-layout")
        if layout.get("display") != "grid" or layout.get("grid-template-columns") != "minmax(0, 1fr) minmax(0, 2fr)":
            bad.append("the list is not one third beside the editor: .params-layout needs grid-template-columns minmax(0, 1fr) minmax(0, 2fr)")
        listed = declared(rest, ".params-list")
        if listed.get("position") != "sticky" or listed.get("top") != "76px":
            bad.append("the list does not keep its place while the editor scrolls: .params-list needs position sticky under the bar")
        if listed.get("max-height") != "calc(100dvh - 92px)" or listed.get("overflow-y") != "auto":
            bad.append("the list is not bounded by the window and scrolling by itself: .params-list lost max-height/overflow-y")
        row = declared(rest, ".params-row")
        if row.get("min-height") != "28px" or row.get("display") != "grid":
            bad.append("the rows of the list are not one height: .params-row needs display grid and min-height 28px")
        name = declared(rest, ".params-row-name")
        if name.get("min-width") != "5em" or name.get("overflow") != "hidden" or name.get("text-overflow") != "ellipsis":
            bad.append("the name of an alias can shrink to nothing: .params-row-name needs min-width 5em and an ellipsis")
        if declared(rest, ".params-system").get("flex") != "none":
            bad.append("the label «system» is squeezed out of the row: .params-system needs flex none")
        if declared(rest, ".params-engines-mark").get("flex-wrap") != "nowrap":
            bad.append("the engine icons wrap and make a row taller: .params-engines-mark needs flex-wrap nowrap")
        width = declared(rest, ".params-page .params-id").get("width", "")
        if not width.endswith("rem") or not 5 <= float(width[:-3] or 0) <= 6.5:
            bad.append("the ID of a row takes the room of the name: .params-page .params-id needs a width of 5 to 6.5rem")
        for selector in (".alias-editor", ".alias-panel", ".alias-tabs"):
            rule = declared(rest, selector)
            if "max-height" in rule or rule.get("overflow") in ("auto", "scroll") or rule.get("overflow-y") in ("auto", "scroll"):
                bad.append(f"a scroll inside the editor's scroll: {selector} has a height or a vertical scroll of its own")
        foot = declared(rest, ".alias-foot")
        if foot.get("position") != "sticky" or foot.get("bottom") != "0":
            bad.append("the foot of the editor goes below the edge of the window: .alias-foot needs position sticky and bottom 0")
        danger = declared(rest, ".params-page .ui-btn--danger")
        if "ui-bad" not in danger.get("color", "") or "ui-bad" not in danger.get("border-color", ""):
            bad.append("the dangerous button looks plain on the page: .params-page .ui-btn--danger needs the red colour and border of ui.css")
        quiet = declared(rest, ".params-page .ui-btn--quiet")
        if quiet.get("border-color") != "transparent" or quiet.get("background") != "transparent":
            bad.append("the quiet button has a frame on the page: .params-page .ui-btn--quiet needs border-color and background transparent")
        narrow = [body for query, body in blocks if "max-width: 900px" in query]
        if not narrow or declared(narrow[0], ".params-layout").get("grid-template-columns") != "minmax(0, 1fr)" \
                or declared(narrow[0], ".params-list").get("position") != "static":
            bad.append("a narrow window keeps the two columns or a pinned list: @media (max-width: 900px) must stack them and unpin the list")
        return bad


def main():
    css = (CSS / "params.css").read_text(encoding="utf-8")
    real = ParamsLayout.problems(css)
    check(real == [], "/params is a list and a card, as issue #649 asks" + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase):
        if find not in css:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        return any(phrase in line for line in ParamsLayout.problems(css.replace(find, replace, 1)))

    check(named("grid-template-columns: minmax(0, 1fr) minmax(0, 2fr);", "grid-template-columns: auto 1fr;", "one third"),
          "negative: the list takes the width of its longest name and the editor dances — named")
    check(named(".params-list { position: sticky;", ".params-list { position: static;", "keep its place"),
          "negative: the list rides away with the page — named")
    check(named("max-height: calc(100dvh - 92px); overflow-y: auto;", "overflow-y: visible;", "bounded by the window"),
          "negative: a long list grows past the window instead of scrolling — named")
    check(named("min-height: 28px;", "min-height: 0;", "one height"),
          "negative: the rows take their own heights — named")
    check(named(".params-row-name { min-width: 5em;", ".params-row-name { min-width: 0;", "shrink to nothing"),
          "negative: the name of an alias can be pressed to 0 px by the icons beside it — named")
    check(named(".params-system { flex: none;", ".params-system { flex: 0 1 auto;", "squeezed out"),
          "negative: the label «system» is pressed out of the row — named")
    check(named("flex-wrap: nowrap; align-items: center; justify-content: flex-end;", "flex-wrap: wrap; align-items: center; justify-content: flex-end;", "icons wrap"),
          "negative: the engine icons wrap under each other — named")
    check(named("box-sizing: border-box; width: 6.4rem;", "box-sizing: border-box; width: 8.4rem;", "takes the room of the name"),
          "negative: the ID frame takes 8.4rem of a row again — named")
    check(named(".alias-panel { display: flex;", ".alias-panel { max-height: 40dvh; overflow: auto; display: flex;", "scroll inside"),
          "negative: the panel of a command scrolls inside the editor — named")
    check(named(".alias-foot { position: sticky; bottom: 0;", ".alias-foot { position: static;", "below the edge"),
          "negative: the foot of the editor rides below the edge of the window — named")
    check(named(".params-page .ui-btn--danger {", ".params-page .ui-btn--other {", "dangerous button looks plain"),
          "negative: the dangerous button looks like a plain one — named")
    check(named(".params-page .ui-btn--quiet { padding: 0 10px; border-color: transparent;", ".params-page .ui-btn--quiet { padding: 0 10px; border-color: red;", "quiet button has a frame"),
          "negative: the quiet button has a frame — named")
    check(named(".params-list { position: static; max-height: none; }", ".params-list { max-height: none; }", "narrow window"),
          "negative: a narrow window keeps the list pinned over the card — named")

    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m)
        return 1
    print("params layout css OK: a list of one third that keeps its place, rows of one height, one scroll — значения и негативы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
