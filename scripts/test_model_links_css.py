#!/usr/bin/env python3
"""Value snapshot: the selected model's jump links to /models and /hf are quiet pill links on the tokens (issue #18).

The owner, 2026-11-12: "чтобы вот я выбрал к примеру какую то модель - и есть кнопка перехода в /models и /hf где эта
модель будет уже введена или выделена". The links stand at the end of the Model node's facts row in the launch block's stage (issue #32,
issue #104; launch-workspace.js LaunchWorkspace.jumps, launch-stage.js modelHtml). What the stylesheets must say:

  - the row of links is a flex row that wraps, taking no height from the prose;
  - each link is a bordered, rounded pill on the surface, in the text colour, a pointer, with a smooth hover;
  - the hover and the focus ring are visible and on the tokens.

Each claim has a positive and a negative pin. The links were measured in headless Chrome.

Run: python3 scripts/test_model_links_css.py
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


class ModelLinks:
    @classmethod
    def problems(cls, css, path_css=""):
        bad = []
        # The facts' row is a claim about the wide page: the narrow media folds it to three columns by design.
        css = CssRules.split(css)[0]
        row = declared(css, ".launch-model-jumps")
        if row.get("display") != "flex" or row.get("flex-wrap") != "wrap" or row.get("flex") != "none":
            bad.append("the link row is not a wrapping flex row that takes no height: .launch-model-jumps")
        link = declared(css, ".launch-model-jump")
        if link.get("display") != "inline-flex" or link.get("text-decoration") != "none":
            bad.append("a jump link is not an inline-flex link without underline: .launch-model-jump")
        if "var(--ui-line)" not in link.get("border", "") or link.get("border-radius") != "var(--ui-r2)":
            bad.append("a jump link lost its token border/radius")
        if link.get("background") != "var(--ui-surface)" or link.get("color") != "var(--ui-text)":
            bad.append("a jump link is not on the surface in the text colour")
        if "transition" not in link:
            bad.append("a jump link's hover does not run smoothly: no transition")
        if not declared(css, ".launch-model-jump:hover"):
            bad.append("a jump link has no hover rule")
        if not declared(css, ".launch-model-jump:focus-visible"):
            bad.append("a jump link has no focus ring")
        facts = declared(path_css, ".launch-stage-facts")
        if facts.get("display") != "flex" or facts.get("flex-wrap") != "wrap":
            bad.append("the facts' row has no room for the links: .launch-stage-facts needs a wrapping flex row (issue #32)")
        if declared(path_css, ".launch-stage-facts .launch-model-jumps").get("margin-inline-start") != "auto":
            bad.append("the links do not stand at the end of the facts' row: .launch-stage-facts .launch-model-jumps needs margin-inline-start: auto")
        for sel in (".launch-model-jumps", ".launch-model-jump", ".launch-model-jump:hover"):
            for name, value in declared(css, sel).items():
                if ("rgba(" in value or "#" in value) and "color-mix" not in value:
                    bad.append(f"{sel} takes a raw colour ({name}: {value}): use a token")
        return bad


def main():
    css = (CSS / "launch-settings.css").read_text(encoding="utf-8")
    path_css = (CSS / "launch-path.css").read_text(encoding="utf-8")
    real = ModelLinks.problems(css, path_css)
    check(real == [], "the jump links are as issue #18 asks" + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase):
        if find not in css:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        return any(phrase in line for line in ModelLinks.problems(css.replace(find, replace, 1), path_css))

    check(named(".launch-model-jump { display: inline-flex;", ".launch-model-jump { display: block;", "not an inline-flex"),
          "negative: the link not an inline-flex pill — named")
    check(named("border: 1px solid var(--ui-line); border-radius: var(--ui-r2); background: var(--ui-surface); color: var(--ui-text);",
                "border: 1px solid var(--ui-line); border-radius: var(--ui-r2); background: var(--ui-surface); color: #fff;", "raw colour"),
          "negative: a raw colour on the link — named")
    check(named(".launch-model-jumps { display: flex; flex: none; gap: var(--ui-s2); flex-wrap: wrap; }",
                ".launch-model-jumps { display: flex; flex: none; gap: var(--ui-s2); flex-wrap: nowrap; }", "not a wrapping"),
          "negative: the link row does not wrap — named")
    end = ".launch-stage-facts .launch-model-jumps { margin-inline-start: auto; }"
    check(end in path_css and any("end of the facts' row" in line for line in ModelLinks.problems(css, path_css.replace(end, ".launch-stage-facts .launch-model-jumps { }", 1))),
          "negative: the links not pushed to the end of the facts' row — named (issue #32)")

    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m)
        return 1
    print("model links css OK: the jump links — значения и негативы")
    return 0


if __name__ == "__main__":
    sys.exit(main())