#!/usr/bin/env python3
"""Value snapshot: the row of facts over a model's texts, and the model's two links at its end (issue #747; the links are issue #18's).

The owner, 2026-11-12: "чтобы вот я выбрал к примеру какую то модель - и есть кнопка перехода в /models и /hf где эта
модель будет уже введена или выделена". The links stand at the end of the row of the model's facts in the launch block's stage (issue #32,
issue #104; launch-workspace.js LaunchWorkspace.jumps, launch-stage.js modelHtml), which issue #747 drew anew: a caption over each fact, and
links in place of pills («2 · Одна карточка», 2026-12-22). What static/css/stage-parts.css must say:

  - the facts and the links stand in one row that wraps, the links at its end;
  - a fact's caption is as small as the path's, over its value; a value keeps to its line and is cut by «…», never by the row's edge;
  - a value nobody knows is quieter than one that is known;
  - a link is words with their mark, underlined under the mouse alone; the ring of the keyboard is visible and on the tokens.

Each claim has a positive and a negative pin. The row is measured in a real Chrome by test_js_model_card_chrome.py.

Run: python3 scripts/test_model_links_css.py
"""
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
    merged = {}
    for sel, decl in CssRules.rules(css):
        if sel == selector:
            merged.update(decl)
    return merged


class ModelLinks:
    @classmethod
    def problems(cls, css):
        bad = []
        for sel, what in ((".stage-facts", "the row of facts"), (".stage-facts dl", "the facts"), (".stage-facts > nav", "the links")):
            row = declared(css, sel)
            if row.get("display") != "flex" or row.get("flex-wrap") != "wrap":
                bad.append(f"{what} do not wrap on a narrow stage: {sel} needs a wrapping flex row")
        if declared(css, ".stage-facts > nav").get("margin-inline-start") != "auto":
            bad.append("the links do not stand at the end of the facts' row: .stage-facts > nav needs margin-inline-start: auto (issue #32)")
        if "var(--ui-fs-caption)" not in declared(css, ".stage-facts dt").get("font", ""):
            bad.append("a fact's caption is not the path's caption: .stage-facts dt needs --ui-fs-caption")
        value = declared(css, ".stage-facts dd")
        if value.get("text-overflow") != "ellipsis" or value.get("overflow") != "hidden" or value.get("white-space") != "nowrap":
            bad.append("a long fact is not cut by «…» in its line: .stage-facts dd")
        if declared(css, '.stage-facts [data-t-state]:not([data-t-state="known"]) > dd').get("color") != "var(--ui-muted)":
            bad.append("a value nobody knows looks like one that is known")
        link = declared(css, ".stage-link")
        if link.get("display") != "inline-flex" or link.get("text-decoration") != "none" or link.get("color") != "var(--ui-text-dim)":
            bad.append("a link is not quiet words with their mark: .stage-link")
        if declared(css, ".stage-link:hover").get("text-decoration") != "underline":
            bad.append("a link says nothing under the mouse: .stage-link:hover")
        if "var(--ui-act-strong)" not in declared(css, ".stage-link:focus-visible").get("outline", ""):
            bad.append("a link has no focus ring: .stage-link:focus-visible")
        for sel in (".stage-facts", ".stage-facts dt", ".stage-facts dd", ".stage-link", ".stage-link:hover"):
            for name, value in declared(css, sel).items():
                if ("rgba(" in value or "#" in value) and "color-mix" not in value:
                    bad.append(f"{sel} takes a raw colour ({name}: {value}): use a token")
        return bad


def main():
    css = (ROOT / "static/css/stage-parts.css").read_text(encoding="utf-8")
    real = ModelLinks.problems(css)
    check(real == [], "the facts and the links are as issue #747 asks" + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase):
        if find not in css:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        return any(phrase in line for line in ModelLinks.problems(css.replace(find, replace, 1)))

    check(named(".stage-facts { display: flex; flex-wrap: wrap;", ".stage-facts { display: flex;", "the row of facts do not wrap"),
          "negative: the row does not wrap — named (on a phone the links would run out of it)")
    check(named("margin-inline-start: auto; }", "}", "end of the facts' row"), "negative: the links not pushed to the end of the facts' row — named (issue #32)")
    check(named(".stage-facts dt { font: 700 var(--ui-fs-caption)/1.25", ".stage-facts dt { font: 700 var(--ui-fs-body)/1.25", "path's caption"),
          "negative: a caption as big as its value — named")
    check(named("overflow: hidden; text-overflow: ellipsis; }", "}", "cut by «…»"), "negative: a long fact runs out of its line — named")
    check(named("> dd { font-weight: 500; color: var(--ui-muted); }", "> dd { font-weight: 500; }", "nobody knows"), "negative: «неизвестно» drawn as a known value — named")
    check(named(".stage-link { display: inline-flex;", ".stage-link { display: block;", "not quiet words"), "negative: a link of a line of its own — named")
    check(named("color: var(--ui-text-dim); font: 550", "color: #fff; font: 550", "raw colour"), "negative: a raw colour on the link — named")
    check(named("text-decoration: underline; text-underline-offset: 3px; }", "}", "under the mouse"), "negative: a link with no hover — named")
    check(named(".stage-link:focus-visible, ", "", "focus ring"),
          "negative: a link with no ring — named")

    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m)
        return 1
    print("model links css OK: the row of facts and its links — значения и негативы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
