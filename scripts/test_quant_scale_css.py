#!/usr/bin/env python3
"""Value snapshot: a quality band of a quant has one colour, and every place that draws a band takes it from there
(issue #210, the owner: «шкала качества» — на /quants и на экране выбора кванта).

Three places draw the same five bands: the chip beside a quant's card (machine.css, issue #73), the word of the
Band column of /quants (quants.css), and the bars of the launch's quant step with the lines under them (launch-quant.css, issue #749; an
axis of dots before it, issue #268).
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
  - a bar and a grade's line have no colour of a band while their name is not a graded one; the line under the bars of a grade is drawn in the
    grade's colour; the frame of the picked bar (`is-on`) is a ring of its own and shifts nothing;
  - the row scrolls inside its room and never widens the page: nothing it stands in is held at its content's width, and its viewport scrolls
    sideways within min-width:0;
  - on a phone (max-width:600px) the launch block is one column and the path a horizontal strip, so the stage takes the whole width
    the bars need — not the 93px the 272px rail beside it left;
  - a swipe meant for the row never moves the whole block (issue #269): the viewport's horizontal scroll is contained
    (overscroll-behavior-x) and the step around it takes only vertical panning (touch-action: pan-y);
  - whether a file is on the machine reads at a glance (issue #268, #749): a bar of one that is not is a dashed frame, nearly empty, and one that
    is stands filled over a mark in the good colour; a file cut short is framed in the bad colour, not in its grade's; the link under a bar is
    drawn as a press, not as a word of a text.

A browser is not in CI, so the stylesheets are read from their text (scripts/_css_rules.py).

Run: python3 scripts/test_quant_scale_css.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _css_rules import CssRules  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CSS = ROOT / "static" / "css"
SHEETS = ("ui.css", "machine.css", "quants.css", "launch-path.css", "launch-quant.css")
BANDS = ("low", "mid", "high", "top", "ref")
#: What a band's rule may set, per sheet: the variable the band's colour goes into.
HOMES = {"machine.css": "--quant-tone", "quants.css": "--band", "launch-quant.css": "--band"}
#: Where a sheet draws a band. /quants draws it twice — the word of the Band column and the note under the
#: table that says what that word means — and both wear the same token, so the sentence and the column cannot
#: be read as two different bands (issue #274).
SELECTORS = {"machine.css": [".machine-quant-chip.is-{}"],
             "quants.css": [".quants-band.is-{}", ".quants-band-note.is-{}"],
             "launch-quant.css": [".launch-quant-band.is-{}", ".launch-quant-bar.is-{}", ".launch-quant-dot.is-{}"]}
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
    step = lambda selector: declared(sheets["launch-quant.css"], selector)  # noqa: E731
    for drawing in (".launch-quant-band", ".launch-quant-bar", ".launch-quant-dot"):
        if step(drawing).get("--band") != "var(--ui-muted)":
            bad.append(f"{drawing} has no colour of its own while its name is not graded")
    if "var(--band)" not in step(".launch-quant-band-words").get("border-top", ""):
        bad.append("the line under the bars of a grade is not in the grade's colour: .launch-quant-band-words border-top")
    on = step(".launch-quant-bar.is-on")
    moved = [part for part in ("margin", "padding", "border", "width", "height") if part in on]
    if moved or "inset 0 0 0 1px" not in on.get("box-shadow", ""):
        bad.append(f"the frame of the picked bar is not a ring of its own (it shifts the bar: {moved or 'no ring'}): .launch-quant-bar.is-on")
    # The row must scroll inside its room, not widen the page (issue #268): whatever it stands in gives way to the stage's width.
    for part, flex in ((".launch-quant", None), (".launch-quant-chart", "1 1 0")):
        if step(part).get("min-width") != "0" or step(part).get("flex") != flex:
            bad.append(f"{part} is held at the row's own width and overflows the stage, so the row could never scroll")
    label = step(".launch-quant-line > span")
    if label.get("color") != "var(--ui-text-dim)" or any(label.get(key, "transparent") != "transparent" for key in ("background", "background-color")):
        bad.append("the memory label must stay dim with the bars visible behind it")
    _, cards = CssRules.split(sheets["launch-quant.css"], "container")
    phone = "\n".join(text for query, text in cards if query == "stage-card (max-width: 560px)")
    if declared(phone, ".launch-quant-legend[data-t-state]").get("flex-basis") != "100%" or any(
        ".launch-quant-legend" in CssRules.subject(sel) and decl.get("display") == "none" for sel, decl in CssRules.rules(phone)
    ):
        bad.append("the size legend must keep a visible row on a phone")
    viewport = step(".launch-quant-viewport")
    if viewport.get("overflow-x") != "auto" or viewport.get("min-width") != "0":
        bad.append("the row does not scroll sideways within its room: .launch-quant-viewport overflow-x/min-width")
    # A swipe meant for the row must not move the whole block (issue #269): its scroll never chains outward, and the step around it takes only
    # vertical panning, so a horizontal swipe landing there drags nothing sideways.
    if viewport.get("overscroll-behavior-x") != "contain":
        bad.append("the row's horizontal scroll chains to the stage/page — swiping past its end would move the whole block: .launch-quant-viewport overscroll-behavior-x")
    if step(".launch-stage:has(.launch-quant)").get("touch-action") != "pan-y":
        bad.append("a horizontal swipe landing beside the row would drag the page/block sideways: the step's touch-action must be pan-y")
    # Whether a file is on the machine must read at a glance (issue #268, #749): a frame for one that is not, a filled bar for one that is.
    absent, cut = step(".launch-quant-bar.is-absent .launch-quant-fill"), step(".launch-quant-bar.is-broken .launch-quant-fill")
    if "dashed" not in absent.get("border", "") or not absent.get("background", "").endswith("transparent)") or "dashed" in step(".launch-quant-fill").get("border", ""):
        bad.append("the bar of a file that is not on the machine does not read as an empty frame: .launch-quant-bar.is-absent .launch-quant-fill")
    if "var(--ui-bad)" not in cut.get("border", ""):
        bad.append("the bar of a file cut short is not in the bad colour: .launch-quant-bar.is-broken .launch-quant-fill")
    if step(".launch-quant-here").get("color") != "var(--ui-good)":
        bad.append("the mark of a file on the machine is not the good colour — the state would not read by colour: .launch-quant-here")
    if step(".launch-quant-fetch").get("text-decoration") != "none":
        bad.append("the link under a bar is underlined as a word of a text: .launch-quant-fetch")
    return bad


def phone_problems(launch_css):
    """On a phone the launch block is one column and the path a horizontal strip, so the quant stage takes the whole width (issue #268,
        the owner: the 272px rail beside the stage left it 93px, room for one bar)."""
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
    check(real == [], "one band, one colour, in all the drawings: a card's chip, the Band column's word of /quants, a bar of the launch and the line under it"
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

    check(named("launch-quant.css", ".launch-quant-line > span {", ".launch-quant-line > span { background: red;", "memory label"),
          "negative: an opaque memory label hides the bars")
    check(named("launch-quant.css", ".launch-quant-legend[data-t-state] { order: 1;", ".launch-quant-legend[data-t-state] { display: none;", "size legend"),
          "negative: the phone loses the size legend")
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
    for old, new, phrase, said in (
        (".launch-quant-bar.is-high, .launch-quant-dot.is-high { --band: var(--ui-band-high); }", ".launch-quant-bar.is-high, .launch-quant-dot.is-high { --band: var(--ui-good); }", "does not say only --band",
         "a bar colours itself — the bar and the line under it would drift apart"),
        (".launch-quant-band, .launch-quant-bar { --band: var(--ui-muted); }", ".launch-quant-band { --band: var(--ui-muted); }", "while its name is not graded",
         "a bar of a name that is not graded has no colour"),
        ("border-top: 3px solid color-mix(in srgb, var(--band) 72%, var(--ui-well));", "border-top: 3px solid var(--ui-line);", "not in the grade's colour",
         "the line under the bars is grey, and the grade is told by its words alone"),
        (".launch-quant-bar.is-on, button.launch-quant-bar.is-on:hover { ", ".launch-quant-bar.is-on, button.launch-quant-bar.is-on:hover { margin: -2px; ", "shifts the bar",
         "the frame of the picked bar moves it"),
        (".launch-quant-chart { position: relative; flex: 1 1 0; min-width: 0; }", ".launch-quant-chart { position: relative; flex: 1 1 auto; }", "could never scroll",
         "the row is held at its own width — it would widen the page instead of scrolling"),
        ("overflow-x: auto; overflow-y: hidden;", "overflow: hidden;", "within its room", "the row does not scroll"),
        (" overscroll-behavior-x: contain;", "", "chains to the stage/page", "a swipe past the row's end moves the whole block"),
        (" touch-action: pan-y;", "", "sideways: the step's touch-action", "a swipe beside the row drags the block"),
        ("border: 1.5px dashed color-mix(in srgb, var(--band) 70%, var(--ui-well));", "border: 0;", "empty frame",
         "a file that is not on the machine loses its frame — the state would not read at a glance"),
        ("border: 1.5px dashed var(--ui-bad);", "border: 1.5px dashed var(--band);", "not in the bad colour", "a file cut short is framed in its grade's colour"),
        (".launch-quant-here { color: var(--ui-good); }", ".launch-quant-here { color: var(--ui-muted); }", "not the good colour", "the mark of a file here loses its colour"),
        ("color: var(--ui-muted); text-decoration: none; }", "color: var(--ui-muted); }", "underlined", "the link under a bar is drawn as a word"),
    ):
        check(named("launch-quant.css", old, new, phrase), f"negative: {said} — named")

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
