#!/usr/bin/env python3
"""Value snapshot: the rows of a machine's models wear one look, and the model picked alone stands out (issue #121).

The owner, 2026-11-15, over the machine page's «Models»: «убери эти выделения фона разные. Не надо выделять тех, у кого ящики. Всех в одну
сортировку по умолчанию, по имени модели. Только если модель выбрали — её строку выделяй как-то красиво, не так, как сейчас».

Until then a model with stopped assemblies wore a stripe down its left and a tint (issue #5; blue since issue #28, whose snapshot,
test_machine_stopped_css.py, this file replaces), a model with no assembly here a quieter name, and the model picked no look of its own.
Read by value from static/css/machine.css:
  * no rule dresses a row of the list by a state of its own: a `.machine-model` compound carries nothing but the pointer over it (`:hover`),
    a row hidden (`[hidden]`) and the pick — not a 📦 (`.has-stopped-configs`), not "no assembly here" (`.is-idle`), not a data attribute,
    not a focus;
  * the pick is read off the row's press, `:has(> .machine-model-choose[aria-pressed="true"])`, the one place a drawing says it
    (test_js_machine_models.py pins that the press alone says it), by a rule at rest — not one only a block of some width holds;
  * its look: a ring in the theme's accent (`--ui-act`, which each theme sets), an outline laid inside the row (`outline-offset` at most 0),
    so it moves nothing and stands over nothing beside it; round corners (a radius token); a light tint of the accent (at most 20 %); the
    row's own line on top and the line of the row under it give way, so no grey line runs along the ring; and the pointer over the row picked
    does not take its tint (the pick outranks every `:hover` of a row);
  * the keyboard's focus is the press's own ring (`.machine-model-choose:focus-visible`, an outline of 2 px at least), apart from the pick's.

The rows of the list beside it, «Assemblies», say an assembly's state with the dot on its icon alone (#737). A state nobody knows may not look stopped
(#772: only a test in a real Chrome held it, and CI has none):
  * the stopped dot is a thin solid ring; the dot of `data-build-phase="unknown"` is a broken one, dotted or dashed, thick enough to be seen as such on
    10 px (2 px at least), and no rule of the plain dot takes that away.

Each claim has a positive pin and a negative one, on a stylesheet written to break it. The order by name is pinned in
test_js_machine_models.py.

Run: python3 scripts/test_machine_models_rows_css.py
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CSS = ROOT / "static" / "css" / "machine.css"

PICKED = '.machine-model:has(> .machine-model-choose[aria-pressed="true"])'
UNDER = PICKED + " + .machine-model"
FOCUS = ".machine-model-choose:focus-visible"
#: What may dress a row of the list, besides nothing: the pointer over it, being hidden, and the pick.
ROW_STATES = {"", ":hover", "[hidden]", PICKED[len(".machine-model"):]}
ROW = re.compile(r"\.machine-model(?![\w-])")
TINT = re.compile(r"color-mix\(in srgb, var\(--ui-act\) (\d+(?:\.\d+)?)%, transparent\)")
_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def masked(selector):
    """The selector with what stands inside brackets and parentheses blotted out, nested ones too: a combinator there is not the selector's."""
    text = selector
    while True:
        blotted = re.sub(r"\([^()]*\)|\[[^\]\[]*\]", lambda m: "_" * len(m.group(0)), text)
        if blotted == text:
            return text
        text = blotted


def compounds(selector):
    """The compounds of a selector, split at its own combinators."""
    out, start = [], 0
    for m in re.finditer(r"\s*[>+~]\s*|\s+", masked(selector)):
        out.append(selector[start:m.start()])
        start = m.end()
    out.append(selector[start:])
    return [part for part in out if part]


def weight(selector):
    """A selector's specificity as the cascade weighs it: `:has(x)` weighs what x weighs, as `:is(x)` does."""
    return CssRules.specificity(selector.replace(":has(", ":is("))


def at_rest(css):
    """The rules outside every @media and @container block, in their order."""
    return CssRules.rules(CssRules.split(CssRules.split(css)[0], at="container")[0])


def declared(rules, selector):
    merged = {}
    for sel, decl in rules:
        if sel == selector:
            merged.update(decl)
    return merged


def problems(css):
    bad = []
    every = CssRules.rules(css)
    for selector, _ in every:
        for compound in compounds(selector):
            if ROW.search(compound) and ROW.sub("", compound, count=1) not in ROW_STATES:
                bad.append(f"{selector}: a row of the list is dressed by «{ROW.sub('', compound, count=1)}» — only the pointer, a row hidden and the pick may dress one")
    rest = at_rest(css)
    picked = declared(rest, PICKED)
    if not picked:
        return bad + ["no rule at rest dresses the model picked: the pick has no look of its own"]
    outline = picked.get("outline", "")
    if "solid" not in outline or "var(--ui-act)" not in outline:
        bad.append(f"the pick's ring is not an outline in the theme's accent, var(--ui-act) (outline: {outline!r})")
    offset = CssRules.px(picked.get("outline-offset"))
    if offset is None or offset > 0:
        bad.append("the pick's ring is not laid inside the row (outline-offset at most 0): it would stand over the rows beside it")
    if not re.fullmatch(r"var\(--ui-r[1-4]\)", picked.get("border-radius", "")):
        bad.append("the pick's ring has no round corners from a radius token")
    tint = TINT.fullmatch(picked.get("background", ""))
    if not tint or not 0 < float(tint.group(1)) <= 20:
        bad.append(f"the pick's tint is not a light one of the accent, at most 20 % of var(--ui-act) (background: {picked.get('background')!r})")
    if picked.get("border-top-color") != "transparent":
        bad.append("the row's own line on top runs across the pick's ring")
    if declared(rest, UNDER).get("border-top-color") != "transparent":
        bad.append("the row under the pick keeps its line along the foot of the ring")
    at = max(i for i, (sel, _) in enumerate(rest) if sel == PICKED)
    for i, (selector, decl) in enumerate(every):
        subject = CssRules.subject(selector)
        if ROW.search(subject) and ":hover" in subject and "background" in decl:
            hover_at = next((j for j, (sel, _) in enumerate(rest) if sel == selector), len(rest))
            if weight(selector) > weight(PICKED) or (weight(selector) == weight(PICKED) and hover_at > at):
                bad.append(f"{selector} outranks the pick: the pointer over the row picked takes its tint away")
    focus = re.match(r"(\d+(?:\.\d+)?)px solid", declared(rest, FOCUS).get("outline", ""))
    if not focus or float(focus.group(1)) < 2:
        bad.append("the keyboard's focus has no ring of its own on the row's press (an outline of 2 px at least)")
    return bad


DOT = re.compile(r"\.machine-builds .*(\.build-icon|\[data-build-phase\b.*) i")
PHASE = re.compile(r'\[data-build-phase="(\w+)"\]')


def ring(css, phase):
    """(px, style) of the ring on the dot of an assembly in this phase, as the cascade weighs every rule at rest about that dot; None for no ring."""
    spoken = sorted((CssRules.specificity(sel), at, decl["border"]) for at, (sel, decl) in enumerate(at_rest(css))
                    if DOT.fullmatch(sel) and "border" in decl and phase in (PHASE.findall(sel) or [phase]))
    said = re.match(r"(\d+(?:\.\d+)?)px (\w+) ", spoken[-1][2]) if spoken else None
    return said and (float(said.group(1)), said.group(2))


def dot_problems(css):
    stopped, unknown = ring(css, "stopped"), ring(css, "unknown")
    if not stopped or stopped[1] != "solid":
        return [f"the dot of an assembly at rest has no solid ring ({stopped}): what an unknown state is told from is gone"]
    if unknown[1] not in ("dotted", "dashed"):
        return [f"the dot of an unknown state looks stopped, a ring {unknown[1]} as that one's"]
    if unknown[0] < 2:
        return [f"the broken ring of an unknown state is {unknown[0]:g} px: on a dot of 10 px it is not told from a solid one"]
    return []


GOOD_DOT = """
.machine-builds .build-icon i { width: 10px; height: 10px; border-radius: 50%; border: 1px solid var(--ui-muted); background: var(--ui-well); }
.machine-builds [data-build-phase="running"] i { background: var(--ui-good); border-color: var(--ui-good); }
.machine-builds [data-build-phase="unknown"] i { border: 2px dotted var(--ui-muted); }
"""
DOT_RULES = [line + "\n" for line in GOOD_DOT.strip().splitlines()]

GOOD = """
.machine-models-heads, .machine-model { display: grid; padding: 0 var(--ui-s1); }
.machine-model[hidden] { display: none; }
.machine-model { min-height: 32px; border-top: 1px solid var(--ui-line); }
.machine-model:hover { background: color-mix(in srgb, var(--ui-text) 5%, transparent); }
.machine-model:has(> .machine-model-choose[aria-pressed="true"]) { border-top-color: transparent; border-radius: var(--ui-r2);
  outline: 1px solid color-mix(in srgb, var(--ui-act) 70%, transparent); outline-offset: -1px; background: color-mix(in srgb, var(--ui-act) 12%, transparent); }
.machine-model:has(> .machine-model-choose[aria-pressed="true"]) + .machine-model { border-top-color: transparent; }
.machine-model-choose:focus-visible { outline: 2px solid var(--ui-act-strong); outline-offset: 1px; }
.machine-model-name { font: 650 var(--ui-fs-body)/1.25 var(--ui-font); }
@container models (max-width: 719px) { .machine-models-heads, .machine-model { --machine-models-cols: minmax(0, 1fr) 96px; } }
"""
PICK_RULE = re.search(r'\.machine-model:has\(> \.machine-model-choose\[aria-pressed="true"\]\) \{[^}]*\}', GOOD).group(0)


def main():
    print("the rows of a machine's models, one look; the model picked, its own:")
    check(problems(GOOD) == [], "every row plain but for the pointer, a row hidden and the pick; the pick ringed in the accent, inside the row, round, "
                                "lightly tinted, no line across its ring; the focus its own ring — no remarks")
    check(problems(GOOD + ".machine-model.has-stopped-configs { box-shadow: inset 3px 0 0 var(--ui-build-engine); }") != [],
          "negative: the 📦 row's stripe back (issues #5, #28) — named")
    check(problems(GOOD + ".machine-model.is-idle .machine-model-name { color: var(--ui-muted); }") != [],
          "negative: a quieter name for a model with no assembly here back — named")
    check(problems(GOOD + '.machine-model[data-machine-model-cells="1"] { background: var(--ui-line); }') != [],
          "negative: a row dressed by a data attribute it says of itself — named")
    check(problems(GOOD.replace(PICKED + " {", ".machine-model:focus-within {")) != [],
          "negative: the pick drawn on a focus, which leaves with the next press elsewhere — named")
    check(problems(GOOD.replace(PICK_RULE, "")) != [], "negative: the model picked with no look of its own (as until issue #121) — named")
    check(problems(GOOD.replace("solid color-mix(in srgb, var(--ui-act) 70%", "solid color-mix(in srgb, var(--ui-build-engine) 70%")) != [],
          "negative: a ring in a colour of its own, not the theme's accent — named")
    check(problems(GOOD.replace("outline-offset: -1px", "outline-offset: 2px")) != [], "negative: a ring laid outside the row — named")
    check(problems(GOOD.replace("border-radius: var(--ui-r2)", "border-radius: 0")) != [], "negative: square corners — named")
    check(problems(GOOD.replace("var(--ui-act) 12%", "var(--ui-act) 40%")) != [], "negative: a heavy tint — named")
    check(problems(GOOD.replace('aria-pressed="true"]) { border-top-color: transparent; ', 'aria-pressed="true"]) { ')) != [],
          "negative: the row's own line across the top of its ring — named")
    check(problems(GOOD.replace(UNDER + " { border-top-color: transparent; }", "")) != [], "negative: the line of the row under the pick along its foot — named")
    check(problems(GOOD.replace(".machine-model:hover {", ".machine-models .machine-models-list .machine-model:hover {")) != [],
          "negative: a pointer's rule that outranks the pick takes its tint away — named")
    check(problems(GOOD.replace(".machine-model:hover {", ".machine-models-list .machine-model:hover {")) == [],
          "a pointer's rule that weighs as much as the pick but stands before it leaves the pick its tint — no remarks")
    check(problems(GOOD.replace("outline: 2px solid var(--ui-act-strong)", "outline: 1px solid var(--ui-act-strong)")) != [],
          "negative: a focus ring as thin as the pick's — named")
    check(problems(GOOD.replace(FOCUS, ".machine-model-choose:hover")) != [], "negative: no ring for the keyboard's focus — named")
    real = CSS.read_text(encoding="utf-8")
    bad = problems(real)
    check(bad == [], "machine.css: one look for every row, and the model picked alone ringed" + (f" — {'; '.join(bad)}" if bad else ""))
    print("the dot of an assembly whose state nobody knows:")
    check(dot_problems(GOOD_DOT) == [], "a broken ring of 2 px beside the thin solid one of a stopped assembly — no remarks")
    check(dot_problems(GOOD_DOT.replace("2px dotted", "2px dashed")) == [], "a dashed one says the same — no remarks")
    for what, css in (("no look of its own", "".join(DOT_RULES[:2])),
                      ("a solid ring", GOOD_DOT.replace("2px dotted", "2px solid")),
                      ("a broken ring too thin to be seen", GOOD_DOT.replace("2px dotted", "1px dotted")),
                      ("the plain dot's rule after its own, which takes it away", "".join(DOT_RULES[1:] + DOT_RULES[:1])),
                      ("the plain dot's rule heavier than its own", GOOD_DOT + ".machine-builds .build-line .build-icon i { border: 1px solid var(--ui-muted); }"),
                      ("a look only in a window of some width", "".join(DOT_RULES[:2]) + "@media (max-width: 445px) { " + DOT_RULES[2] + "}")):
        check(dot_problems(css) != [], f"negative: {what} — named")
    bad = dot_problems(real)
    check(bad == [], "machine.css: an unknown state does not look stopped" + (f" — {'; '.join(bad)}" if bad else ""))
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  -", m)
        return 1
    print("machine models rows css snapshot holds")
    return 0


sys.exit(main())
