#!/usr/bin/env python3
"""Value snapshot: the 24h cloud-error block is compact and says its state by colour (issue #9, the owner 2026-11-12).

"эти вот блоки с ошибками - сделать разворачиваемыми, компактными. Можно помечать желтым если были ошибки. Чтобы я
разворачивал и смотрел. если ошибок нет - то пусть как сейчас зеленые". Two panels share the .cloud-api-issues box:
the breaker-tripped endpoints above a pool's step (cloud.js cloudApiIssuesHtml, red, with a retry) and the 24h
data-plane errors on an account's card (usage-stats.js upstreamErrorsHtml). What the stylesheets must say:

  - the breaker panel keeps its red (--bad): it has no recovered state, and the 24h block's colours must not bleed into it;
  - the 24h block (.upstream) is yellow (--warn) while any error is still unrecovered — border, background and the line;
  - once every row recovered (.upstream.all-resolved) it is green (--good), and green outweighs yellow in the cascade;
  - the compact line is a button that keeps the title's look: full width, no border, no background of its own, the pointer,
    and NO `font` shorthand — the class gives the 10px size, a shorthand would reset it; its margin-bottom is 0 while the
    list is folded and comes back (3px) only when aria-expanded says the list stands under it; its min-height is 0 — the
    global `button { min-height: 34px }` (cards.css) otherwise reserves an empty second line under the folded text
    (the owner, issue #54: "лишняя строка пустая вторая идет");
  - the recovered note is green by the GLOBAL token (--ok is defined only inside hf.css, not for this page);
  - --warn and --good are defined in base.css, and no other stylesheet talks over these boxes.

The markup side (one line by default, the list on click, the fold per account) is pinned in test_js_usage_stats.py,
test_js_pool_board.py and test_js_cloud.py. Each claim here has a positive and a negative pin.

Run: python3 scripts/test_cloud_errors_css.py
"""
import re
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
    """Every declaration of every rule whose selector is exactly this one, the later one over the earlier."""
    merged = {}
    for sel, decl in CssRules.rules(css):
        if sel == selector:
            merged.update(decl)
    return merged


class CloudErrors:
    BOXES = (".cloud-api-issues", ".cloud-api-issues-title", ".cloud-api-issues-caret", ".cloud-api-issue")
    GUARDED = ("color", "border", "border-color", "background", "display", "cursor", "font", "font-size",
               "margin-bottom", "width", "padding", "text-align", "opacity", "height", "min-height")

    @classmethod
    def problems(cls, modals_css, base_css, others=None):
        bad = []
        breaker = declared(modals_css, ".cloud-api-issues")
        if "var(--bad)" not in breaker.get("border", "") or "var(--bad)" not in breaker.get("background", ""):
            bad.append("the breaker panel is no longer red: .cloud-api-issues lost its --bad border/background (it has no recovered state)")
        if declared(modals_css, ".cloud-api-issues-title").get("color") != "var(--bad)":
            bad.append("the breaker panel's title is no longer red: .cloud-api-issues-title does not say color: var(--bad)")
        up = declared(modals_css, ".cloud-api-issues.upstream")
        if "var(--warn)" not in up.get("border-color", "") or "var(--warn)" not in up.get("background", ""):
            bad.append("the 24h block with live errors is not yellow: .cloud-api-issues.upstream lost its --warn border/background")
        if declared(modals_css, ".cloud-api-issues.upstream .cloud-api-issues-title").get("color") != "var(--warn)":
            bad.append("the 24h block's line is not yellow while an error is unrecovered")
        ok = declared(modals_css, ".cloud-api-issues.upstream.all-resolved")
        if "var(--good)" not in ok.get("border-color", "") or "var(--good)" not in ok.get("background", ""):
            bad.append("the recovered 24h block is not green: .upstream.all-resolved lost its --good border/background")
        if declared(modals_css, ".cloud-api-issues.upstream.all-resolved .cloud-api-issues-title").get("color") != "var(--good)":
            bad.append("the recovered 24h block's line is not green")
        if CssRules.specificity(".cloud-api-issues.upstream.all-resolved") <= CssRules.specificity(".cloud-api-issues.upstream"):
            bad.append("green cannot win over yellow: .upstream.all-resolved is not the heavier selector")
        btn = declared(modals_css, "button.cloud-api-issues-title")
        for prop, value in (("display", "flex"), ("width", "100%"), ("cursor", "pointer"), ("border", "0"),
                            ("background", "none"), ("padding", "0"), ("text-align", "left"),
                            ("font-family", "inherit"), ("margin-bottom", "0"), ("min-height", "0")):
            if btn.get(prop) != value:
                bad.append(f"the compact line is not a plain full-width button: button.cloud-api-issues-title has no {prop}: {value}")
        if "font" in btn:
            bad.append("the button's font shorthand resets the title's 10px: the class gives the size, the button must not set font")
        if CssRules.specificity("button.cloud-api-issues-title") <= CssRules.specificity(".cloud-api-issues-title"):
            bad.append("the title's margin-bottom 3px wins over the button's 0: the folded line keeps a gap under it")
        if declared(modals_css, 'button.cloud-api-issues-title[aria-expanded="true"]').get("margin-bottom") != "3px":
            bad.append("the room under the line does not come back when the list unfolds (aria-expanded=true)")
        if declared(modals_css, ".cloud-api-issue.is-resolved-note").get("color") != "var(--good)":
            bad.append("the recovered note is not green by the global token (--ok is defined only inside hf.css, not here)")
        for token in ("--warn", "--good"):
            if not re.search(re.escape(token) + r"\s*:", base_css):
                bad.append(f"base.css no longer defines {token}: the block's colour has nothing to borrow")
        for name, css in (others or {}).items():
            for sel, decl in CssRules.rules(css):
                subject = CssRules.subject(sel)
                for box in cls.BOXES:
                    if re.search(re.escape(box) + r"(?![\w-])", subject) and any(p in decl for p in cls.GUARDED):
                        bad.append(f"{name} talks over {box} ({sel}): its rule belongs in modals.css")
        return bad


def real_files():
    css = {path.name: path.read_text(encoding="utf-8") for path in sorted(CSS.glob("*.css"))}
    return css["modals.css"], css["base.css"], {n: t for n, t in css.items() if n not in ("modals.css", "base.css")}


def main():
    modals, base, others = real_files()
    real = CloudErrors.problems(modals, base, others)
    check(real == [], "the 24h block's colours and its compact button are as issue #9 asks" + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase):
        if find not in modals:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        found = CloudErrors.problems(modals.replace(find, replace, 1), base, others)
        return any(phrase in line for line in found)

    check(named("border: 1px solid color-mix(in srgb, var(--bad) 35%, transparent);",
                "border: 1px solid color-mix(in srgb, var(--warn) 35%, transparent);", "breaker panel is no longer red"),
          "negative: the breaker panel painted yellow with the 24h block — named (it stays red, it has no recovered state)")
    check(named(".cloud-api-issues.upstream {\n  border-color: color-mix(in srgb, var(--warn) 45%, transparent);",
                ".cloud-api-issues.upstream {\n  border-color: color-mix(in srgb, var(--bad) 45%, transparent);", "not yellow"),
          "negative: live errors painted red like the breaker — named (the owner asked yellow)")
    check(named(".cloud-api-issues.upstream.all-resolved {\n  border-color: color-mix(in srgb, var(--good) 45%, transparent);",
                ".cloud-api-issues.upstream.all-resolved {\n  border-color: color-mix(in srgb, var(--muted) 45%, transparent);", "not green"),
          "negative: the recovered block grey again, as before issue #9 — named (the owner asked green)")
    check(named("background: none; font-family: inherit; text-align: left; cursor: pointer;",
                "background: none; font-family: inherit; text-align: left; cursor: default;", "cursor: pointer"),
          "negative: the line that unfolds the list without the pointer — named")
    check(named("display: flex; align-items: baseline; gap: 5px; width: 100%; min-height: 0; margin-bottom: 0; padding: 0; border: 0;",
                "font: 12px sans-serif; display: flex; align-items: baseline; gap: 5px; width: 100%; min-height: 0; margin-bottom: 0; padding: 0; border: 0;",
                "font shorthand"),
          "negative: a font shorthand on the button resets the title's 10px — named")
    check(named("display: flex; align-items: baseline; gap: 5px; width: 100%; min-height: 0; margin-bottom: 0; padding: 0; border: 0;",
                "display: flex; align-items: baseline; gap: 5px; width: 100%; margin-bottom: 0; padding: 0; border: 0;",
                "min-height: 0"),
          "negative: the global button height (34px) reserves an empty second line under the folded text — named (issue #54)")
    check(named('button.cloud-api-issues-title[aria-expanded="true"] { margin-bottom: 3px; }',
                'button.cloud-api-issues-title[aria-expanded="true"] { margin-bottom: 0; }', "does not come back"),
          "negative: the unfolded list stands flush against the line — named")
    check(named(".cloud-api-issue.is-resolved-note { color: var(--good); opacity: .9; }",
                ".cloud-api-issue.is-resolved-note { color: var(--ok, var(--muted)); opacity: .9; }", "global token"),
          "negative: the note borrows --ok, which only hf.css defines — named (it falls back to grey on this page)")

    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m)
        return 1
    print("cloud errors css OK: the 24h block compact, yellow while live, green once recovered — значения и негативы")
    return 0


if __name__ == "__main__":
    sys.exit(main())