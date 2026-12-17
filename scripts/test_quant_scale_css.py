#!/usr/bin/env python3
"""Value snapshot: a quality band of a quant has one colour, and every place that draws a band takes it from there
(issue #210, the owner: «шкала качества» — на /quants и на экране выбора кванта).

Three places draw the same five bands: the chip beside a quant's card (machine.css, issue #73), the word of the
Band column of /quants (quants.css), and the dot-axis of the launch's quant step (launch-path.css, issue #268).
Before the issue each of them kept its own words and its own colour for a band: the chip's tone stood in machine.css,
and a scale drawn today would have repeated it a second time and a third — three places where «near-lossless» could
start meaning a different colour. So the tone's name is QuantName's (one reading, JS), the colour is a token of
ui.css (`--ui-band-*`), and a drawing says only which token it wears.

/quants used to draw the bands a second way, as a scale of 44 chips with a step per band (issue #210). Issue #274
removed that list — the same names printed twice, with ranges that overlapped — and its styles with it; the band's
word in the table's own column is what wears the colour now.

Pinned by value, each claim with a named negative:
  - the five tokens exist in ui.css, each a colour of the theme's own language;
  - each of the three sheets has, for every place it draws a band, one rule per band, and that rule sets nothing but the band's variable to its token;
  - no band's rule in any of them colours itself from a state token again — the chip's old `var(--ui-good)` is gone;
  - the launch's axis is a block with room between its parts (`.launch-quant-axis`), its bar walks the five bands' tokens, and a dot is
    placed absolutely by its average; the mark of the picked dot (`is-on`) is a ring of its own and shifts nothing;
  - the axis' own block and its absence words are on the tokens;
  - the quant step's one grid column is minmax(0,1fr) and its viewport scrolls sideways within min-width:0 — the line scrolls inside
    its room, never widens the page (an auto column would size to the whole carousel and overflow the stage);
  - on a phone (max-width:600px) the launch block is one column and the path a horizontal strip, so the stage takes the whole width
    the approved phone carousel needs — not the 93px the 272px rail beside it left;
  - a swipe meant for the line never moves the whole block (issue #269): the viewport's horizontal scroll is contained
    (overscroll-behavior-x) and the step's surfaces outside the line take only vertical panning (touch-action: pan-y);
  - a selected absent or unweighed card wears one contour (issue #269): solid frame, not the absence dash over the selection ring;
  - whether a file is on the machine reads at a glance (issue #268, the owner's chosen «Вариант 1»): a lacking dot is a hollow ring
    (ground centre, band rim), and every card carries a status badge — green solid for here, grey dashed for lacking.

A browser is not in CI, so the stylesheets are read from their text (scripts/_css_rules.py).

Run: python3 scripts/test_quant_scale_css.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CSS = ROOT / "static" / "css"
SHEETS = ("ui.css", "machine.css", "quants.css", "launch-path.css")
BANDS = ("low", "mid", "high", "top", "ref")
#: What a band's rule may set, per sheet: the variable the band's colour goes into.
HOMES = {"machine.css": "--quant-tone", "quants.css": "--band", "launch-path.css": "--band"}
#: Where a sheet draws a band. /quants draws it twice — the word of the Band column and the note under the
#: table that says what that word means — and both wear the same token, so the sentence and the column cannot
#: be read as two different bands (issue #274).
SELECTORS = {"machine.css": [".machine-quant-chip.is-{}"],
             "quants.css": [".quants-band.is-{}", ".quants-band-note.is-{}"],
             "launch-path.css": [".launch-quant-dot.is-{}"]}
#: A colour a band's rule may not name any more: the state token it used to take directly.
OWN_COLOURS = ("var(--ui-busy)", "var(--ui-good)", "var(--ui-act)", "var(--ui-build-quant)")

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


def problems(sheets):
    bad = []
    ui = sheets["ui.css"]
    root = declared(ui, ":root")
    for band in BANDS:
        token = root.get(f"--ui-band-{band}")
        if not token:
            bad.append(f"ui.css has no --ui-band-{band} token: a band has no colour to wear")
        elif not token.startswith("var(--ui-"):
            bad.append(f"--ui-band-{band} is not a colour of the theme's language: {token}")
    for name, variable in HOMES.items():
        for drawing in SELECTORS[name]:
            for band in BANDS:
                rule = declared(sheets[name], drawing.format(band))
                want = {variable: f"var(--ui-band-{band})"}
                if rule != want:
                    bad.append(f"{drawing.format(band)} does not say only {variable}: var(--ui-band-{band}) — it says {rule}")
        # The band's colour lives in the token, not in the drawing.
        for selector, declarations in CssRules.rules(sheets[name]):
            if any(selector.endswith(f".is-{band}") for band in BANDS) and any(colour in " ".join(declarations.values()) for colour in OWN_COLOURS):
                bad.append(f"{selector} of {name} colours a band by itself again")
    dot = declared(sheets["launch-path.css"], ".launch-quant-dot")
    if dot.get("--band") != "var(--ui-muted)":
        bad.append("a dot has no colour while it is not a band yet (no tone): .launch-quant-dot --band")
    if dot.get("position") != "absolute":
        bad.append("a dot is not placed on the axis by its average: .launch-quant-dot position")
    on = declared(sheets["launch-path.css"], ".launch-quant-dot.is-on")
    moved = [part for part in ("margin", "margin-top", "padding", "left", "top") if part in on]
    if moved or "color-mix" not in on.get("box-shadow", ""):
        bad.append(f"the mark of the picked dot is not a ring of its own (it shifts the dot: {moved or 'no ring'}): .launch-quant-dot.is-on")
    axis = declared(sheets["launch-path.css"], ".launch-quant-axis")
    if axis.get("display") != "grid" or not axis.get("gap"):
        bad.append("the axis, its ends and its note are not a block with room between them: .launch-quant-axis")
    bar = declared(sheets["launch-path.css"], ".launch-quant-axis-bar")
    if "linear-gradient" not in bar.get("background", "") or "var(--ui-band-low)" not in bar.get("background", ""):
        bad.append("the axis bar does not walk the five bands' tokens: .launch-quant-axis-bar background")
    note = declared(sheets["launch-path.css"], ".launch-quant-axis-note")
    if "var(--ui-fs-fact)" not in note.get("font", ""):
        bad.append("the axis' absence words are not the fact size: .launch-quant-axis-note")
    # The line must scroll inside its room, not widen the page (issue #268). An auto grid column would size to the carousel's whole
    # line and overflow the stage, so the viewport could never shrink and scroll; minmax(0,1fr) holds it to the stage's width.
    quant = declared(sheets["launch-path.css"], ".launch-quant")
    if quant.get("grid-template-columns") != "minmax(0, 1fr)":
        bad.append("the quant step's column is not minmax(0,1fr) — an auto column sizes to the whole line and overflows the stage, so the carousel could never scroll: .launch-quant grid-template-columns")
    viewport = declared(sheets["launch-path.css"], ".launch-quant-viewport")
    if viewport.get("overflow-x") != "auto" or viewport.get("min-width") != "0":
        bad.append("the carousel's viewport does not scroll sideways within its room: .launch-quant-viewport overflow-x/min-width")
    # A swipe meant for the line must not move the whole block (issue #269): the viewport's horizontal scroll never chains outward, and the
    # step's surfaces outside the line take only vertical panning, so a horizontal swipe landing there drags nothing sideways.
    if viewport.get("overscroll-behavior-x") != "contain":
        bad.append("the carousel's horizontal scroll chains to the stage/page — swiping past the line's end would move the whole block: .launch-quant-viewport overscroll-behavior-x")
    for sel in (".launch-quant-axis", ".launch-quant-selrow", ".launch-quant-swipe"):
        if declared(sheets["launch-path.css"], sel).get("touch-action") != "pan-y":
            bad.append(f"a horizontal swipe landing on {sel} would drag the page/block sideways: touch-action must be pan-y")
    # A selected card wears one contour (issue #269): the absence dash over the selection ring read as a broken double outline.
    for sel in (".launch-quant-card.is-on.is-absent", ".launch-quant-card.is-on.is-unweighed"):
        if declared(sheets["launch-path.css"], sel).get("border-style") != "solid":
            bad.append(f"a selected absent/unweighed card draws the absence dash over the selection ring — a double contour: {sel} border-style")
    # Whether a file is on the machine must read at a glance (issue #268, the owner's chosen «Вариант 1»): a lacking dot is a hollow ring
    # (ground centre, band rim), not a faded disc, and every card carries a status badge — green solid for here, grey dashed for lacking.
    absent_dot = declared(sheets["launch-path.css"], ".launch-quant-dot.is-absent")
    if absent_dot.get("background") != "var(--ui-ground)" or absent_dot.get("border-color") != "var(--band)":
        bad.append("a lacking quant's dot is not a hollow ring (ground centre, band rim) — a faded disc does not read at a glance: .launch-quant-dot.is-absent")
    here_badge = declared(sheets["launch-path.css"], ".launch-quant-card-status.is-here")
    if here_badge.get("color") != "var(--ui-good)":
        bad.append("the here status badge is not the good colour — the state would not read by colour: .launch-quant-card-status.is-here color")
    absent_badge = declared(sheets["launch-path.css"], ".launch-quant-card-status.is-absent")
    if absent_badge.get("border-style") != "dashed":
        bad.append("the lacking status badge is not dashed — it would read the same as the here badge: .launch-quant-card-status.is-absent border-style")
    # In a read-only (saved) assembly the lacking badge is the one way to the files: a real link (issue #270). It must behave as a link.
    link_badge = declared(sheets["launch-path.css"], "a.launch-quant-card-status")
    if link_badge.get("cursor") != "pointer" or link_badge.get("text-decoration") != "none":
        bad.append("the lacking badge link does not read/behave as a link (pointer, no underline): a.launch-quant-card-status")
    # In a pressable card the same badge is a span carrying data-quant-download (issue #270, every mode): it too must read as clickable.
    press_badge = declared(sheets["launch-path.css"], ".launch-quant-card-status[data-quant-download]")
    if press_badge.get("cursor") != "pointer":
        bad.append("the pressable lacking badge (data-quant-download) does not read as clickable: .launch-quant-card-status[data-quant-download] cursor")
    return bad


def phone_problems(launch_css):
    """On a phone the launch block is one column and the path a horizontal strip, so the quant stage takes the whole width (issue #268,
    the owner: the approved phone carousel needs it — the 272px rail beside the stage left it 93px, no 200px card could fit)."""
    _, blocks = CssRules.split(launch_css, "media")
    phone = [text for query, text in blocks if "max-width: 600px" in query]
    if not phone:
        return ["launch-path.css has no phone block (max-width: 600px): the stage would keep sharing its width with the 272px rail"]
    rules = {}
    for text in phone:
        for sel, decl in CssRules.rules(text):
            rules.setdefault(sel, {}).update(decl)
    bad = []
    if rules.get(".machine-build.is-path", {}).get("grid-template-columns") != "minmax(0, 1fr)":
        bad.append("on a phone the launch block is not one column: the stage must take the whole width, not share it with the rail")
    if rules.get(".launch-path-rail", {}).get("flex-direction") != "row":
        bad.append("on a phone the path is not a horizontal strip of steps: .launch-path-rail flex-direction must be row")
    return bad


def main():
    sheets = {name: (CSS / name).read_text(encoding="utf-8") for name in SHEETS}
    real = problems(sheets)
    check(real == [], "one band, one colour, in all three drawings: a card's chip, the Band column's word of /quants, a dot of the launch's axis"
          + (f" — {'; '.join(real)}" if real else ""))

    phone = phone_problems(sheets["launch-path.css"])
    check(phone == [], "on a phone the launch stage takes the whole width: the block one column, the path a horizontal strip of steps on top"
          + (f" — {'; '.join(phone)}" if phone else ""))
    vert = sheets["launch-path.css"].replace(".launch-path-rail { flex-direction: row; align-items: stretch;",
                                             ".launch-path-rail { flex-direction: column; align-items: stretch;", 1)
    check(any("horizontal strip" in line for line in phone_problems(vert)),
          "negative: the path stays a vertical rail on a phone — the stage would share its width with the rail again — named")

    def named(sheet, find, replace, phrase):
        if find not in sheets[sheet]:
            check(False, f"the anchor {find!r} of {sheet} is still in the stylesheet — update the snapshot")
            return False
        again = dict(sheets, **{sheet: sheets[sheet].replace(find, replace, 1)})
        return any(phrase in line for line in problems(again))

    check(named("machine.css", ".machine-quant-chip.is-top { --quant-tone: var(--ui-band-top); }",
                ".machine-quant-chip.is-top { --quant-tone: var(--ui-good); }", "colours a band by itself"),
          "negative: the chip takes a band's colour for itself again, as before — named")
    check(named("ui.css", "  --ui-band-high: var(--ui-good);\n", "\n", "no --ui-band-high token"),
          "negative: a band has no token of its own, so every drawing would invent a colour — named")
    check(named("quants.css", ".quants-band.is-high { --band: var(--ui-band-high); }",
                ".quants-band.is-high { --band: var(--ui-good); }", "does not say only --band"),
          "negative: the Band column's word colours itself — the column and the card's chip would drift apart — named")
    check(named("quants.css", ".quants-band-note.is-high { --band: var(--ui-band-high); }",
                ".quants-band-note.is-high { --band: var(--ui-good); }", "does not say only --band"),
          "negative: the note under the table colours a band for itself — its sentence and the column beside it would mean two colours — named")
    check(named("launch-path.css", ".launch-quant-dot.is-high { --band: var(--ui-band-high); }",
                ".launch-quant-dot.is-high { --band: var(--ui-good); }", "does not say only --band"),
          "negative: a dot of the axis colours itself — two scales would drift apart — named")
    check(named("launch-path.css", ".launch-quant-dot { --band: var(--ui-muted); position: absolute;",
                ".launch-quant-dot { --band: var(--ui-good); position: absolute;", "no colour while it is not a band"),
          "negative: a dot has a colour before it is a band — named")
    check(named("launch-path.css", ".launch-quant-dot.is-on { width: 19px;",
                ".launch-quant-dot.is-on { margin-top: -2px; width: 19px;", "shifts the dot"),
          "negative: the mark of the picked dot shifts it off its average — named")
    check(named("launch-path.css", ".launch-quant-axis-note { margin: 0; color: var(--ui-muted); font: 400 var(--ui-fs-fact)/1.4 var(--ui-font); }",
                ".launch-quant-axis-note { margin: 0; color: var(--ui-muted); }", "absence words"),
          "negative: the absence words have no size of their own on the tokens — named")
    check(named("launch-path.css", ".launch-quant { display: grid; grid-template-columns: minmax(0, 1fr); gap: var(--ui-s2); }",
                ".launch-quant { display: grid; gap: var(--ui-s2); }", "could never scroll"),
          "negative: the quant step's column goes back to auto — the line would widen the page instead of scrolling — named")
    check(named("launch-path.css", "  overscroll-behavior-x: contain;\n", "\n", "chains to the stage/page"),
          "negative: the viewport's horizontal scroll chains outward again — a swipe past the line's end moves the whole block — named")
    check(named("launch-path.css", ".launch-quant-axis { display: grid; gap: var(--ui-s1); padding: var(--ui-s5) var(--ui-s2) 0; touch-action: pan-y; }",
                ".launch-quant-axis { display: grid; gap: var(--ui-s1); padding: var(--ui-s5) var(--ui-s2) 0; }", "drag the page/block sideways"),
          "negative: the axis takes horizontal panning again — a swipe meant for the line drags the block — named")
    check(named("launch-path.css", ".launch-quant-card.is-on.is-absent { border-style: solid; border-color: var(--ui-build-quant); }",
                ".launch-quant-card.is-on.is-absent { border-style: dashed; border-color: var(--ui-build-quant); }", "double contour"),
          "negative: a selected absent card draws the absence dash over the selection ring again — named")
    check(named("launch-path.css", ".launch-quant-dot.is-absent { background: var(--ui-ground); border-color: var(--band); }",
                ".launch-quant-dot.is-absent { opacity: .5; }", "hollow ring"),
          "negative: a lacking dot goes back to a faded disc — the state would not read at a glance — named")
    check(named("launch-path.css", ".launch-quant-card-status.is-here { color: var(--ui-good);",
                ".launch-quant-card-status.is-here { color: var(--ui-muted);", "not the good colour"),
          "negative: the here badge loses the good colour — the state would not read by colour — named")
    check(named("launch-path.css", ".launch-quant-card-status.is-absent { color: var(--ui-muted); border-width: 1px; border-style: dashed; border-color: var(--ui-line-strong); background: transparent; }",
                ".launch-quant-card-status.is-absent { color: var(--ui-muted); border-width: 1px; border-style: solid; border-color: var(--ui-line-strong); background: transparent; }", "not dashed"),
          "negative: the lacking badge goes solid — it would read the same as the here badge — named")
    check(named("launch-path.css", "a.launch-quant-card-status, .launch-quant-card-status[data-quant-download] { cursor: pointer; text-decoration: none; }",
                "a.launch-quant-card-status, .launch-quant-card-status[data-quant-download] { cursor: default; text-decoration: none; }", "behave as a link"),
          "negative: the saved-assembly badge link loses its pointer — it would not read as clickable — named")
    check(named("launch-path.css", "a.launch-quant-card-status, .launch-quant-card-status[data-quant-download] { cursor: pointer; text-decoration: none; }",
                "a.launch-quant-card-status { cursor: pointer; text-decoration: none; }", "read as clickable"),
          "negative: the pressable badge loses its clickable rule — a span promising download would not read as clickable — named")

    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for line in _fail:
            print("  - " + line)
        return 1
    print("quant scale css OK: пять полос в пяти токенах, три рисунка берут цвет только там — значения и негативы")
    return 0


if __name__ == "__main__":
    sys.exit(main())
