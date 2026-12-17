#!/usr/bin/env python3
"""Value snapshot: the red plan-limit banner's folded line is ONE line (issue #54, the owner 2026-11-13).

"вот тут видишь зеленые и красные блоки - у них зачем то лишняя строка пустая вторая идет. одной думаю в таком
состоянии было бы достаточно". Symptom: on Routing the collapsed banner stood two lines tall while its text took
one. Source: the global `button { min-height: 34px }` (cards.css) — the title button zeroes the global padding and
border but never reset min-height, so 34px stood reserved for a 16.2px line. Consequence: ~18px of empty second
line on every collapsed card. Remedy: min-height: 0 on the title, pinned here; the green twin's same reset lives
in test_cloud_errors_css.py. Measured in the browser at a realistic card: the folded banner is 34.2px — one
16.2px line, the banner's own 8px padding each side, 1px border each side; nothing else.

What the stylesheets must say:

  - the banner box keeps its own compact look: 12px/1.35, 8px 10px padding, the 8px radius;
  - the folded line is a plain full-width button: the banner's colour and font inherited (font: inherit — the
    banner gives the size, weight and line-height), no margin, padding or border of its own, the pointer,
    and min-height: 0 — the class outweighs the global `button` rule, so the reset wins whatever the load order;
  - the room for the details stands only in the details' own margins (keeps 3px, the blocked banner's keeps 6px,
    the provider's own words 3px) — the markup draws them only while unfolded (test_js_usage_stats.py), so a
    folded banner reserves nothing under its line;
  - no other stylesheet talks over these boxes.

The markup side (one button by default, keeps/own on click, the fold per account) is pinned in
test_js_usage_stats.py and test_js_pool_board.py. Each claim here has a positive and a negative pin.

Run: python3 scripts/test_sub_banner_css.py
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


class SubBannerCss:
    BOXES = (".sub-usage-banner", ".sub-usage-banner-title", ".sub-usage-banner-caret",
             ".sub-usage-banner-keeps", ".sub-usage-banner-own")
    GUARDED = ("color", "border", "background", "display", "cursor", "font", "font-size", "font-weight",
               "margin", "margin-top", "padding", "width", "height", "min-height", "line-height", "text-align")

    @classmethod
    def problems(cls, modals_css, others=None):
        bad = []
        box = declared(modals_css, ".sub-usage-banner")
        for prop, value in (("border-radius", "8px"), ("padding", "8px 10px"), ("font-size", "12px"),
                            ("font-weight", "600"), ("line-height", "1.35")):
            if box.get(prop) != value:
                bad.append(f"the banner box lost its compact look: .sub-usage-banner has no {prop}: {value}")
        title = declared(modals_css, ".sub-usage-banner-title")
        for prop, value in (("display", "flex"), ("align-items", "baseline"), ("gap", "5px"), ("width", "100%"),
                            ("min-height", "0"), ("margin", "0"), ("padding", "0"), ("border", "0"),
                            ("background", "none"), ("color", "inherit"), ("font", "inherit"),
                            ("text-align", "left"), ("cursor", "pointer")):
            if title.get(prop) != value:
                bad.append(f"the folded line is not a plain full-width button: .sub-usage-banner-title has no {prop}: {value}")
        if CssRules.specificity(".sub-usage-banner-title") <= CssRules.specificity("button"):
            bad.append("the global button rule outweighs the title: the min-height reset cannot win the cascade")
        if declared(modals_css, ".sub-usage-banner-title:focus-visible").get("outline") != "2px solid currentcolor":
            bad.append("the folded line keeps no keyboard focus ring")
        if declared(modals_css, ".sub-usage-banner-caret").get("font-size") != "10px":
            bad.append("the caret no longer stands smaller than the line")
        keeps = declared(modals_css, ".sub-usage-banner-keeps")
        if keeps.get("margin-top") != "3px" or keeps.get("font-weight") != "500":
            bad.append("the details' own room is gone: .sub-usage-banner-keeps must keep margin-top: 3px and font-weight: 500")
        blocked_keeps = declared(modals_css, ".sub-usage-banner.blocked .sub-usage-banner-keeps")
        if blocked_keeps.get("margin-top") != "6px":
            bad.append("the blocked banner's keeps no longer stand 6px under the line once unfolded")
        if CssRules.specificity(".sub-usage-banner.blocked .sub-usage-banner-keeps") <= CssRules.specificity(".sub-usage-banner-keeps"):
            bad.append("the blocked banner's 6px cannot win over the keeps' own 3px")
        own = declared(modals_css, ".sub-usage-banner-own")
        if own.get("margin-top") != "3px" or own.get("font-size") != "11px" or own.get("font-weight") != "400":
            bad.append("the provider's own words lost their look: .sub-usage-banner-own wants margin-top: 3px, 11px, weight 400")
        for name, css in (others or {}).items():
            for sel, decl in CssRules.rules(css):
                subject = CssRules.subject(sel)
                for box_name in cls.BOXES:
                    if re.search(re.escape(box_name) + r"(?![\w-])", subject) and any(p in decl for p in cls.GUARDED):
                        bad.append(f"{name} talks over {box_name} ({sel}): its rule belongs in modals.css")
        return bad


def real_files():
    css = {path.name: path.read_text(encoding="utf-8") for path in sorted(CSS.glob("*.css"))}
    return css["modals.css"], {n: t for n, t in css.items() if n != "modals.css"}


def main():
    modals, others = real_files()
    real = SubBannerCss.problems(modals, others)
    check(real == [], "the red banner's folded line is one line and its details keep their room (issue #54)"
          + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase):
        if find not in modals:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        found = SubBannerCss.problems(modals.replace(find, replace, 1), others)
        return any(phrase in line for line in found)

    check(named("width: 100%; min-height: 0; margin: 0; padding: 0; border: 0; background: none; color: inherit; font: inherit;",
                "width: 100%; margin: 0; padding: 0; border: 0; background: none; color: inherit; font: inherit;",
                "min-height: 0"),
          "negative: the global button height (34px) reserves an empty second line under the folded text — named (issue #54)")
    check(named("color: inherit; font: inherit; text-align: left; cursor: pointer; }",
                "color: inherit; font: inherit; text-align: left; cursor: default; }", "cursor: pointer"),
          "negative: the line that unfolds the banner without the pointer — named")
    check(named("color: inherit; font: inherit; text-align: left; cursor: pointer; }",
                "color: inherit; font-size: 12px; text-align: left; cursor: pointer; }", "font: inherit"),
          "negative: a font-size in place of the shorthand drops the banner's weight and line-height — named")
    check(named(".sub-usage-banner.blocked .sub-usage-banner-keeps { margin-top: 6px; }",
                ".sub-usage-banner.blocked .sub-usage-banner-keeps { margin-top: 0; }", "6px under the line"),
          "negative: the unfolded keeps stand flush against the line — named")
    check(named(".sub-usage-banner-own { font-weight: 400; margin-top: 3px; color: var(--muted); font-size: 11px; }",
                ".sub-usage-banner-own { font-weight: 400; margin-top: 0; color: var(--muted); font-size: 11px; }",
                "margin-top: 3px"),
          "negative: the provider's words stand flush against the keeps — named")
    over = SubBannerCss.problems(modals, {**others, "cards.css": others["cards.css"] + "\n.sub-usage-banner-title { min-height: 34px; }\n"})
    check(any("talks over .sub-usage-banner-title" in line for line in over),
          "negative: another stylesheet reserves the button height over the title again — named (the reset lives in modals.css alone)")

    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m)
        return 1
    print("sub banner css OK: свёрнутая строка — одна, детали со своим отступом только в развёрнутом — значения и негативы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
