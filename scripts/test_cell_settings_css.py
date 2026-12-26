#!/usr/bin/env python3
"""Value snapshot: the Settings step is styled under its own root, its search hides without redrawing, and the service fields stand in their order.

Since issue #197 (track B) the step lists the settings of a build (since #651 its aliases; since #752 one a row, settings-table.js) and opens the
engine's own fields by moving the one editor (`#cellEditor`) into itself. What the stylesheets (static/css/settings-step.css — the step,
static/css/fold.css — the moved editor) must say for the look and the caret not to come back, read from their text (scripts/_css_rules.py — a
browser is not in CI):

  - the controls hang on the step's own root (`.settings-room`), never on a window or a page that holds it (`.cw .cws-…`): the same rows are
    drawn for a saved assembly and for a new one, and outside their root they would fall back to the board's own inputs and buttons;
  - the star (`.settings-room .cws-star`) is a small mark, not a button: no background, no border, no padding, and `min-height: 0` (the board
    gives every button 34px); pressed (`.on`), it is the page's yellow;
  - the search works by class, and a hidden row stays in the DOM: `.is-away` is `display: none` on a row and on a group with no row left, and no
    rule heavier than it gives either a box again; the same goes for a field inside the moved editor (`#cellEditor .field.cws-off`) — nothing is
    redrawn while the person types, so the caret survives.

Since issue #650 (the owner's mockup 4) the second half of the step shows the moved editor as one column, in the mockup's order — the rules of
the host give its parts an `order`, as the editor's markup stays one node (#196); that the launch command stands last, under the editor, is the
markup's to say since #752 (the pin `service_fields` of test_js_cell_settings.py):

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


class StepLook:
    #: The controls the board styles for itself, which the step must restyle wherever it is drawn, by the root of the step.
    CONTROLS = {"the search": ".settings-room .setting-find > input", "the star": ".settings-room .cws-star"}
    #: Put away by the search — in the table and in the editor moved into the step, the hiding is the same: a class, and the element stays.
    AWAY = (".setting-row.is-away", ".setting-group.is-away")
    FIELD_OFF = "#cellEditor .field.cws-off"
    #: A field of the engine's tab panels gives its third row no height (monitor.css); the one with the words of what is saved now under it (#750) does.
    SAVED_NOW = ".topo-edit-form .advanced-tab-panel .field:has(> .bv-saved-now)"
    #: What a person changed and did not save: a setting of the table, and a detail of the build — its note (#764). One colour; the words of what is saved now
    #: under the note's field, on a line of their own.
    CHANGED = (".setting-row.is-changed", ".setting-group.is-details dl > .is-changed")
    NOTE_SAVED_NOW = ".setting-group.is-details .bv-saved-now"
    #: With «— not saved yet» after it the name of the note makes two lines: together no higher than its field, or all under it goes down at the first letter.
    NOTE_NAME = ".setting-group.is-details .is-changed > dt"
    NOTE_FIELD = ".settings-room .nsd-note-input"

    @classmethod
    def problems(cls, step_css, fold_css):
        bad = []
        rules = SecondHalfOrder.rules(step_css)
        selectors = {sel for _place, sel, _said in rules}
        bound = sorted(sel for sel in selectors | {sel for sel, _decl in CssRules.rules(fold_css)} if re.match(r"\.cw\s+\.(?:cws|setting)-", sel))
        if bound:
            bad.append("the step is styled in the cell window only — the same rows outside it draw bare: " + ", ".join(bound))
        for name, selector in cls.CONTROLS.items():
            if selector not in selectors:
                bad.append(f"no rule styles {name} under the step's root ({selector})")
        stale = declared(step_css, ".setting-card:has(> .setting-command.is-asking) .sr-line:not(.is-pattern)").get("opacity")
        if not stale or stale != declared(step_css, ".setting-command.is-asking .setting-command-words").get("opacity"):
            bad.append("old row words must dim with the pending command")
        star = declared(step_css, cls.CONTROLS["the star"])
        if star.get("background") != "none" or star.get("border") != "0" or CssRules.px(star.get("padding", "")) != 0:
            bad.append("the star is drawn as a button: .settings-room .cws-star needs background: none, border: 0 and padding: 0")
        if star.get("min-height") != "0":
            bad.append("the star takes the board's button height: .settings-room .cws-star needs min-height: 0")
        if declared(step_css, ".settings-room .cws-star.on").get("color") != "var(--ui-busy)":
            bad.append("a pressed star does not look pressed: .settings-room .cws-star.on needs color: var(--ui-busy)")
        for away in cls.AWAY:
            box = away.rsplit(".", 1)[0]
            hiding = max(((SecondHalfOrder.weight(sel), place) for place, sel, said in rules if sel == away and said.get("display") == "none"), default=None)
            over = [sel for place, sel, said in rules if said.get("display", "none") != "none" and CssRules.subject(sel).startswith(box)
                    and hiding and (SecondHalfOrder.weight(sel), place) > hiding]
            if hiding is None or over:
                bad.append(f"what the search puts away is drawn anyway: {away} needs display: none, and nothing heavier over it" + (f" ({', '.join(over)})" if over else ""))
        if declared(step_css, ".setting-say:has(+ .setting-list:empty:last-child)").get("border-bottom") != "0":
            bad.append("a card that is one line ends with two lines: .setting-say over an empty list needs border-bottom: 0, for the card has a frame of its own")
        if declared(fold_css, cls.FIELD_OFF).get("display") != "none":
            bad.append(f"the filtered editor field is drawn anyway: {cls.FIELD_OFF} needs display: none")
        if declared(fold_css, cls.SAVED_NOW).get("grid-template-rows", "").split()[-1:] != ["auto"]:
            bad.append("the words of what is saved now take no room under a field: they lie over the next field's name")
        colours = [next((said["background"] for _place, sel, said in rules if sel == one and "background" in said), None) for one in cls.CHANGED]
        if None in colours or len(set(colours)) != 1:
            bad.append(f"a note typed and not saved is not coloured as a changed setting: {' and '.join(cls.CHANGED)} have {colours}")
        if declared(step_css, cls.NOTE_SAVED_NOW).get("flex") != "1 0 100%":
            bad.append(f"the words of what is saved now stand beside the note's press: {cls.NOTE_SAVED_NOW} needs flex: 1 0 100%")
        line, field = CssRules.px(declared(step_css, cls.NOTE_NAME).get("line-height", "")), CssRules.px(declared(step_css, cls.NOTE_FIELD).get("min-height", ""))
        if not line or not field or 2 * line > field:
            bad.append(f"the first letter of a note moves all that stands under it: two lines of its name ({line}) are higher than its field ({field})")
        return bad


class SecondHalfOrder:
    """The order of the second half's parts (#650, the owner's mockup 4), read as the cascade decides it: for each part, the rule that
    names it against the rule that names every part of the editor (`DEFAULT`), the heavier winning, the later of two of one weight."""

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
    fold, step = ((ROOT / "static" / "css" / name).read_text(encoding="utf-8") for name in ("fold.css", "settings-step.css"))
    real = StepLook.problems(step, fold)
    check(real == [], "the step is styled under its own root, its star is a quiet mark, the search hides by class, and a note not saved is seen as such"
          + (f" — {'; '.join(real)}" if real else ""))

    def named(find, replace, phrase):
        if find not in step + fold:
            check(False, f"the anchor {find!r} is still in the stylesheets — update the snapshot")
            return False
        return any(phrase in line for line in StepLook.problems(step.replace(find, replace, 1), fold.replace(find, replace, 1)))

    check(named(".setting-card:has(> .setting-command.is-asking) .sr-line:not(.is-pattern)", ".unrelated", "old row words"),
          "negative: only the bottom command dims while the row still looks current")
    check(named(".settings-room .cws-star {", ".cw .cws-star {", "styled in the cell window only"),
          "negative: a control rule hung on the cell window again — outside it the rows draw bare — named")
    check(named(".settings-room .cws-star {", ".settings-room .cws-mark {", "no rule styles the star"),
          "negative: no rule for the star at all (as 1.3.638 shipped it) — named")
    check(named(".settings-room .setting-find > input {", ".setting-find > input {", "no rule styles the search"),
          "negative: the search with a rule lighter than the board's own for a field — named")
    # The anchor starts at the star's own size: the same quiet line opens other marks of the step, and mutating one of those would test nothing.
    star = "width: 24px; height: 24px; min-height: 0; margin: 0; padding: 0; border: 0; border-radius: var(--ui-r1); background: none;"
    check(named(star, star.replace("border: 0;", "border: 1px solid var(--ui-line);").replace("background: none;", "background: var(--ui-raised);"), "drawn as a button"),
          "negative: a star with a background and a border — a button — named")
    check(named(star, star.replace(" min-height: 0;", ""), "board's button height"), "negative: a star without min-height: 0 takes the board's 34px — named")
    check(named(".settings-room .cws-star.on { color: var(--ui-busy); }", ".settings-room .cws-star.on { color: var(--ui-text); }", "does not look pressed"),
          "negative: a pressed star the colour of an unpressed one — named")
    away = ".setting-group.is-away, .setting-row.is-away { display: none; }"
    check(named(away, away.replace("display: none", "opacity: .3"), "puts away is drawn anyway: .setting-row.is-away"),
          "negative: a row the search put away is shown again — named")
    check(named(away, ".setting-row.is-away { display: none; }", "puts away is drawn anyway: .setting-group.is-away"), "negative: the head of a group with no row left — named")
    check(named(".setting-row.is-main { height: 33px; }", ".setting-list .setting-row.is-main { display: grid; height: 33px; }", "nothing heavier over it (.setting-list .setting-row.is-main)"),
          "negative: a heavier rule gives a row put away its box again — named")
    check(named(".setting-say:has(+ .setting-list:empty:last-child) { border-bottom: 0; }", "", "ends with two lines"),
          "negative: a line about the whole step that stands alone («Pick an engine ID first») over its own line and the card's — named")
    check(named("#cellEditor .field.cws-off { display: none; }", "#cellEditor .field.cws-off { display: block; }", "filtered editor field is drawn anyway"),
          "negative: a filtered editor field shown again — the editor not filtered at all — named")

    check(named(":has(> .bv-saved-now) { grid-template-rows: 16px 28px auto; }", ":has(> .bv-saved-now) { grid-template-rows: 16px 28px 0; }", "take no room"),
          "negative: the words of what is saved now laid over the next field — named")
    check(named(".setting-row.is-changed, .setting-group.is-details dl > .is-changed {", ".setting-row.is-changed {", "is not coloured as a changed setting"),
          "negative: a note typed and not saved looks like a saved one — named")
    check(named(".setting-group.is-details .is-changed > dt { line-height: 15px; }", "", "moves all that stands under it"),
          "negative: the name of a note not saved, two lines of it, higher than its field — named")
    check(named(".setting-group.is-details .bv-saved-now { flex: 1 0 100%; }", "", "beside the note's press"),
          "negative: the words of what is saved now squeezed in beside the press of the note — named")

    order = SecondHalfOrder.problems(fold)
    check(order == [], "the second half stands in the mockup's order: service fields, assembly fields, own words"
          + (f" — {'; '.join(order)}" if order else ""))

    def misordered(find, replace, phrase):
        if find not in fold:
            check(False, f"the anchor {find!r} is still in the stylesheet — update the snapshot")
            return False
        return any(phrase in line for line in SecondHalfOrder.problems(fold.replace(find, replace, 1)))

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
    print("cell settings css OK: the step is styled under its own root, its star is a quiet mark, the search hides by class,"
          " the service fields stand in the mockup's order")
    return 0


if __name__ == "__main__":
    sys.exit(main())
