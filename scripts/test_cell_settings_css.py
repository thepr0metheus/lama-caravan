#!/usr/bin/env python3
"""Value snapshot: the cell window's Settings tab draws meanings over the moved editor, and its filter hides without redrawing.

Since issue #197 (track B) the tab lists the cell's settings (`.cwm` rows; since #651 its aliases, cell-settings.js) and opens the
engine's full fields by moving the one editor (`#cellEditor`) into itself; the list of twin widgets the tab drew with is gone. What the
stylesheet (static/css/fold.css) must say for the look and the caret not to come back, read from its text (scripts/_css_rules.py — a
browser is not in CI):

  - the controls hang on the editor's own root (`.cws`), never on the cell window (`.cw .cws-…`): the same `.cwm` rows launch-settings.js
    draws on the machine page, where no `.cw` stands — there they would fall back to the board's own inputs and buttons;
  - the star (`.cws .cws-star`) is a small mark, not a button: no background, no border, no padding, and `min-height: 0` (the board
    gives every button 34px); pressed (`.on`), it is the board's yellow;
  - the filter works by class, and a hidden row stays in the DOM: `.cws-off` is `display: none` both on a meaning row
    (`.cwm.cws-off`) and on a field inside the moved editor (`#cellEditor .field.cws-off`), `.cws-found` is a tint — nothing is
    redrawn while the person types, so the caret survives.

Since issue #650 (the owner's mockup 4) the tab's second half shows the moved editor as one column, in the mockup's order — the rules of
the host give its parts an `order`, as the editor's markup stays one node (#196):

  - the line of the build stands last, under the editor (`.cws[data-cws-half="fields"]`: the host before the line layer);
  - the service fields first — the model and its name, then its place, then the scout's cache and the tools —, then the assembly's
    fields, then its own words: each part by the rule that wins the cascade for it, weighed as the browser weighs it (`:is()` as its
    heaviest argument), against the rule every other part of the editor takes;
  - a part form.js moves into a tab panel (the chat template's) takes the assembly fields' order, not none: a part no rule orders
    stands first, above the service fields;
  - the editor's header (its title and a second Tour button) and its two old command panels are not drawn there.

Each claim has a positive and a negative pin.

Run: python3 scripts/test_cell_settings_css.py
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
    merged = {}
    for sel, decl in CssRules.rules(css):
        if sel == selector:
            merged.update(decl)
    return merged


class EditorLook:
    #: The controls the board styles for itself, which the tab must restyle wherever it is drawn.
    CONTROLS = (".cws-query", ".cws-star")
    #: Filtered away — in the meanings layer and in the editor moved into the tab, the hiding is the same rule's word.
    HIDDEN = {".cwm.cws-off": "the filtered meaning row is drawn anyway: .cwm.cws-off needs display: none",
              "#cellEditor .field.cws-off": "the filtered editor field is drawn anyway: #cellEditor .field.cws-off needs display: none"}
    #: A field of the engine's tab panels gives its third row no height (monitor.css); the one with the words of what is saved now under it (#750) does.
    SAVED_NOW = ".topo-edit-form .advanced-tab-panel .field:has(> .bv-saved-now)"

    @classmethod
    def problems(cls, fold_css):
        bad = []
        selectors = [sel for sel, _decl in CssRules.rules(fold_css)]
        bound = sorted({sel for sel in selectors if sel.startswith(".cw .cws-")})
        if bound:
            bad.append("the editor is styled in the cell window only — the same rows outside it draw bare: " + ", ".join(bound))
        for control in cls.CONTROLS:
            if ".cws " + control not in selectors:
                bad.append(f"no rule styles {control} under the editor's root (.cws {control})")
        star = declared(fold_css, ".cws .cws-star")
        if star.get("background") != "transparent" or star.get("border") != "0" or CssRules.px(star.get("padding", "")) != 0:
            bad.append("the star is drawn as a button: .cws .cws-star needs background: transparent, border: 0 and padding: 0")
        if star.get("min-height") != "0":
            bad.append("the star takes the board's button height: .cws .cws-star needs min-height: 0")
        if declared(fold_css, ".cws .cws-star.on").get("color") != "var(--yellow)":
            bad.append("a pressed star does not look pressed: .cws .cws-star.on needs color: var(--yellow)")
        for sel, phrase in cls.HIDDEN.items():
            if declared(fold_css, sel).get("display") != "none":
                bad.append(phrase)
        if declared(fold_css, cls.SAVED_NOW).get("grid-template-rows", "").split()[-1:] != ["auto"]:
            bad.append("the words of what is saved now take no room under a field: they lie over the next field's name")
        return bad


class SecondHalfOrder:
    """The order of the second half's parts (#650, the owner's mockup 4), read as the cascade decides it: for each part, the rule that
    names it against the rule that names every part of the editor (`DEFAULT`), the heavier winning, the later of two of one weight."""

    HOST = '.cws[data-cws-half="fields"] > .cws-engine'
    LINE = '.cws[data-cws-half="fields"] > [data-cw-layer="line"]'
    #: The rule every part of the editor takes: the children of its form, its fields, its aside and its tab panels.
    DEFAULT = ".topo-edit-form, #tr-llamaFields, .topo-edit-aside, .advanced-tab-panel) > *"
    #: The parts by the words of the selector that names each, in the mockup's order: a group stands wholly before the next.
    GROUPS = (
        ("the service fields' head and the model", ('.tr-block-head[data-tr-block="service"]', ".model-file-field", ".model-name-field")),
        ("the model's place", ("#tr-computeTarget", "#tr-placementMap", ".aside-host-stats")),
        ("the scout's cache and the tools", ("#tr-cacheRow", "#tr-llamaAside > *")),
        ("the assembly's fields", (None,)),
        ("the assembly's own words", ('.tr-block-head[data-tr-block="own"]', ".extra-args-group")),
    )

    @staticmethod
    def selectors(head):
        """The selectors of a rule's head, split at the commas outside parentheses (`:is(a, b)` stays one selector's part)."""
        out, depth, start = [], 0, 0
        for i, ch in enumerate(head):
            depth += (ch == "(") - (ch == ")")
            if ch == "," and depth == 0:
                out.append(head[start:i])
                start = i + 1
        out.append(head[start:])
        return [" ".join(one.split()) for one in out if one.strip()]

    @classmethod
    def rules(cls, css):
        """(place, selector, {property: value}) of each selector of the stylesheet at rest, in its order."""
        text, _blocks = CssRules.split(css)
        found = []
        for head, body in CssRules.RULE.findall(text):
            said = {}
            for part in body.split(";"):
                if ":" in part:
                    name, _, value = part.partition(":")
                    said[name.strip().lower()] = value.strip().lower()
            for selector in cls.selectors(head):
                found.append((len(found), selector, said))
        return found

    @classmethod
    def weight(cls, selector):
        """The selector's specificity as the browser weighs it: each `:is(list)` as its heaviest argument."""
        total = [0, 0, 0]
        def heaviest(match):
            best = max((CssRules.specificity(one) for one in cls.selectors(match.group(1))), default=(0, 0, 0))
            for i in range(3):
                total[i] += best[i]
            return ""
        rest = re.sub(r":is\(([^()]*)\)", heaviest, selector)
        own = CssRules.specificity(rest)
        return tuple(total[i] + own[i] for i in range(3))

    @classmethod
    def order(cls, rules, word):
        """The order the part named by `word` takes: the winner of its own rule and the default; None where no rule orders it."""
        def named(test):
            return [(cls.weight(sel), place, said["order"]) for place, sel, said in rules if "order" in said and test(sel)]
        default = named(lambda sel: cls.DEFAULT in sel)
        own = named(lambda sel: word in sel and cls.DEFAULT not in sel) if word else []
        won = max(own + default, default=None)
        return int(won[2]) if won and won[2].lstrip("-").isdigit() else None

    @classmethod
    def problems(cls, fold_css):
        bad = []
        rules = cls.rules(fold_css)
        exact = {sel: said for _place, sel, said in rules}
        host, line = exact.get(cls.HOST, {}).get("order"), exact.get(cls.LINE, {}).get("order")
        if not (host and line and host.isdigit() and line.isdigit() and int(line) > int(host)):
            bad.append("the line does not stand last: the second half needs the host's order below the line layer's")
        orders = [(name, [cls.order(rules, word) for word in words]) for name, words in cls.GROUPS]
        if any(None in said for _name, said in orders):
            bad.append("a part of the second half is ordered by no rule: " + ", ".join(name for name, said in orders if None in said))
        else:
            for (name, said), (later, next_said) in zip(orders, orders[1:]):
                if max(said) >= min(next_said):
                    bad.append(f"{name} do not stand wholly before {later} (orders {said} and {next_said})")
        if not any(cls.DEFAULT in sel for _place, sel, said in rules if "order" in said):
            bad.append("a part moved into a tab panel (the chat template's) takes no order and stands above the service fields")
        if exact.get(".cws-engine #cellEditor > .topo-edit-header", {}).get("display") != "none":
            bad.append("the editor's header (its title and a second Tour button) is drawn in the tab")
        if not any("#tr-previewCmdline" in sel and said.get("display") == "none" for _place, sel, said in rules):
            bad.append("the editor's old command panels repeat the line in the tab")
        return bad


def main():
    fold = (ROOT / "static" / "css" / "fold.css").read_text(encoding="utf-8")
    real = EditorLook.problems(fold)
    check(real == [], "the tab is styled under its own root, its star is a quiet mark, and the filter hides by class"
          + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase):
        if find not in fold:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        return any(phrase in line for line in EditorLook.problems(fold.replace(find, replace, 1)))

    check(named(".cws .cws-star {", ".cw .cws-star {", "styled in the cell window only"),
          "negative: a control rule hung on the cell window again — outside it the rows draw bare — named")
    check(named(".cws .cws-star {", ".cws .cws-mark {", "no rule styles .cws-star"),
          "negative: no rule for the star at all (as 1.3.638 shipped it) — named")
    # The two-line anchor: the same quiet-mark line opens .cwm .launch-field-remove, and mutating that would test nothing.
    check(named("min-height: 0; margin: 0; padding: 0;\n  border: 0; border-radius: 6px; background: transparent; color: var(--muted);",
                "min-height: 0; margin: 0; padding: 0;\n  border: 1px solid var(--line); border-radius: 6px; background: var(--panel); color: var(--muted);",
                "drawn as a button"),
          "negative: a star with a background and a border — a button — named")
    check(named("  flex: none; width: 22px; height: 22px; min-height: 0; margin: 0; padding: 0;",
                "  flex: none; width: 22px; height: 22px; margin: 0; padding: 0;", "board's button height"),
          "negative: a star without min-height: 0 takes the board's 34px — named")
    check(named(".cws .cws-star.on { opacity: 1; color: var(--yellow); }", ".cws .cws-star.on { opacity: 1; }", "does not look pressed"),
          "negative: a pressed star the colour of an unpressed one — named")
    check(named(".cwm.cws-off { display: none; }", ".cwm.cws-off { display: block; }", "filtered meaning row is drawn anyway"),
          "negative: a filtered meaning row shown again — the filter redrawn instead of hid — named")
    check(named("#cellEditor .field.cws-off { display: none; }", "#cellEditor .field.cws-off { display: block; }", "filtered editor field is drawn anyway"),
          "negative: a filtered editor field shown again — the editor not filtered at all — named")

    check(named(":has(> .bv-saved-now) { grid-template-rows: 16px 28px auto; }", ":has(> .bv-saved-now) { grid-template-rows: 16px 28px 0; }", "take no room"),
          "negative: the words of what is saved now laid over the next field — named")

    order = SecondHalfOrder.problems(fold)
    check(order == [], "the second half stands in the mockup's order: service fields, assembly fields, own words, the line last"
          + (f" — {'; '.join(order)}" if order else ""))

    def misordered(find, replace, phrase):
        if find not in fold:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        return any(phrase in line for line in SecondHalfOrder.problems(fold.replace(find, replace, 1)))

    check(misordered('.cws[data-cws-half="fields"] > [data-cw-layer="line"] { order: 2; }',
                     '.cws[data-cws-half="fields"] > [data-cw-layer="line"] { order: 0; }', "the line does not stand last"),
          "negative: the line above the editor again (round 1 of #650 drew it first) — named")
    check(misordered(".topo-edit-aside, .advanced-tab-panel) > *", ".topo-edit-aside) > *", "moved into a tab panel"),
          "negative: the tab panels' parts left unordered — the chat template above the service fields — named")
    check(misordered('.cws-engine #cellEditor #llamaRemoteEditForm > :is(.tr-block-head[data-tr-block="service"]',
                     '.cws-engine #cellEditor :is(.tr-block-head[data-tr-block="service"]', "do not stand wholly before"),
          "negative: the service fields' rule lighter than the default — the default wins, the model stands among the assembly fields — named")
    check(misordered('.extra-args-group) { order: 6; }', '.extra-args-group) { order: 4; }', "do not stand wholly before"),
          "negative: the own words above the assembly fields — named")
    check(misordered(".cws-engine #cellEditor > .topo-edit-header { display: none; }",
                     ".cws-engine #cellEditor > .topo-edit-header { display: flex; }", "editor's header"),
          "negative: the editor's header back in the tab — named")
    check(misordered("#tr-previewCmdline)) { display: none; }", "#tr-previewCmdline)) { opacity: 1; }", "old command panels"),
          "negative: the old command panels back in the tab — named")

    print()
    if _fail:
        print(f"cell settings css: {len(_fail)} FAILED")
        return 1
    print("cell settings css OK: the tab is styled under its own root, its star is a quiet mark, the filter hides by class,"
          " the second half stands in the mockup's order")
    return 0


if __name__ == "__main__":
    sys.exit(main())
