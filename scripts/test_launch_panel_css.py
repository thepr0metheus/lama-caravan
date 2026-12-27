#!/usr/bin/env python3
"""Value snapshot: the launch path's two switches — one form, their state changes running smoothly (issue #4), each showing its state as
the owner chose it on 2026-12-27 (issue #753) — static/css/launch-safety.css.

The switch in the path (issue #104, the owner's form 2 «Путь сбоку»): the old strip stood the two switches in a column of their own beside the
steps, the case stretched to meet the engine shelf's bottom line (issue #4). The strip is gone, and with it that column, its grid and the shelf
it met; the switch has one form —

  - a row (`display: flex`, `align-items: center`): the tile and, at its right, its words;
  - the tile keeps its size (`flex: none`, 30 × 34 px, the owner's mock-up), whatever the words beside it say, and is not raised by what every
    button of the page has (`min-height: 0`, cards.css `button`);
  - the words take the rest of the row and may shrink to it (`.launch-safety-words`: `flex: 1 1 auto`, `min-width: 0`);
  - no rule of the old strip is left: the switches' column (`.launch-safety`), its grid (`.machine-build`), the shelf's row, a second
    form (`.is-row`) — the page writes none of them.

The look (issue #753; the owner, 2026-12-27, over a picture of the tile: «еще переключатели такие надо реализовать»). It replaces the look of
2026-11-14 (issue #87, variant Г): the marks I and O, the cover with its lock and stripes, the lamp and the current are gone, their rules and
their two colours with them.

  - the tile has a frame of its switch's colour, blue for the lock and red for the power, and the frame outweighs the grey one that cards.css
    gives every button under the pointer (`button:hover`): with one class it turned grey under the mouse;
  - in it one plate: at the bottom and grey — off, at the top and of the frame's colour — on, both by `is-on`;
  - on its way (`is-moving`) the plate is amber and blinks, still under reduced motion; in trouble (`is-trouble`) it is red and hollow, so
    «not answering» with its plate at the top is never read as running, whose plate is red and solid;
  - a press that is not allowed fades the tile whole, as the page's other shut presses are; one on its way is not faded: it is watched;
  - the words are grey, green under `is-good` (ready, running), amber and red with the plate. Their colour is one property of the switch, set by
    rules of one weight: rules of two weights coloured «failed to start» green over its red.

  the smooth changes (issue #4)
  - the plate slides (`bottom`) and changes its colour (`background`, `border-color`), the tile fades (`opacity`), the words change their colour;
  - a drawing that replaces the switches holds their transitions still for one beat (`is-still`) while the old state takes
    hold, then releases into the new (launch-safety.js LaunchSafetyMotion) — the transition runs instead of jumping;
  - `prefers-reduced-motion: reduce` stills every one of them.

  the words
  - the label stands on one line (`white-space: nowrap`) and never breaks inside a word (no `overflow-wrap: anywhere`: «Зафиксироват /
    ь», issue #96): the widest label of the six languages fits the narrowest room a label has — measured in a browser (MEASURED below);
  - the line of what is happening now takes two lines at most (a clamp of two), wrapped, and is not hyphenated by itself (`hyphens:
    manual`): hyphenation cut «можно зафик-сировать» where the word fitted the next line whole. Two lines hold every line of the six
    languages — measured in a browser by scripts/test_js_launch_path.py (PathWords), with the path's other words.

Each claim has a positive and a negative pin. A browser is not in CI, so the stylesheet is read from its text (scripts/_css_rules.py); the look,
the press, the pointer and the keyboard are gone through in a real Chrome by scripts/test_js_launch_switches_chrome.py.

Run: python3 scripts/test_launch_panel_css.py
"""
import json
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
    """Every declaration of every rule whose selector is exactly this one, the later one over the earlier."""
    merged = {}
    for sel, decl in CssRules.rules(css):
        if sel == selector:
            merged.update(decl)
    return merged


class LaunchPanelCss:
    REDUCED = "(prefers-reduced-motion: reduce)"
    #: The tile by the rules that draw it: its frame must outweigh `button:hover` of cards.css, so it is named under its switch.
    TILE = ".launch-safety-switch > .launch-safety-toggle"
    #: The parts that move, each with the selector of its transition, of the beat it is held still for, and what the transition carries.
    MOVING = ((TILE, ".launch-safety-switch.is-still > .launch-safety-toggle", ("opacity",)),
              (".launch-safety-plate", ".launch-safety-switch.is-still .launch-safety-plate", ("bottom", "background", "border-color")),
              (".launch-safety-state", ".launch-safety-switch.is-still .launch-safety-state", ("color",)))
    #: What is gone: the old strip's column of switches (issue #4; none of it is written by the page since issue #104) and the switch of 2026-11-14.
    STRIP = (re.compile(r"(^|[\s>,])\.launch-safety(?![\w-])"), re.compile(r"^\.machine-build$"),
             re.compile(r"\.machine-build-shelf(?![\w-])"), re.compile(r"\.is-row(?![\w-])"))
    OLD = re.compile(r"\.launch-safety-(?:case|cover|led|positions|lever|circuit)(?![\w-])|\.is-(?:open|armed|active|ready)(?![\w-])")

    @classmethod
    def problems(cls, css):
        rest, blocks = CssRules.split(css)
        reduced = "\n".join(text for query, text in blocks if query == cls.REDUCED)
        bad = []
        # The switch in the path: a row, the tile of its own size, the words taking the rest.
        switch, tile, words = declared(rest, ".launch-safety-switch"), declared(rest, cls.TILE), declared(rest, ".launch-safety-words")
        if switch.get("display") != "flex" or switch.get("align-items") != "center" or switch.get("flex-direction", "row") != "row":
            bad.append("the switch is not a row: .launch-safety-switch needs display: flex and align-items: center — its tile, and its words at its right (issue #104)")
        if tile.get("flex") != "none" or tile.get("box-sizing") != "border-box" or (tile.get("width"), tile.get("height"), tile.get("min-height")) != ("30px", "34px", "0"):
            bad.append("the tile is not the owner's 30 × 34 px, or does not keep it: it needs flex: none, box-sizing: border-box and min-height: 0 — "
                       "the words beside it would squeeze it, and cards.css keeps every button 34 px high inside its own padding (issue #753)")
        if words.get("flex") != "1 1 auto" or words.get("min-width") != "0":
            bad.append("the words do not take the rest of the row: .launch-safety-words needs flex: 1 1 auto and min-width: 0")
        left = [sel for sel, _ in CssRules.rules(css) if any(pattern.search(sel) for pattern in cls.STRIP)]
        if left:
            bad.append(f"a rule of the old strip is left ({', '.join(left)}): its column of switches, its grid and its shelf are gone, and the switch has one form (issue #104)")
        old = [sel for sel, _ in CssRules.rules(css) if "launch-safety" in sel and cls.OLD.search(sel)]
        if old:
            bad.append(f"a rule of the switch of 2026-11-14 is left ({', '.join(old)}): the marks, the cover, the lamp and the current are gone (issue #753)")
        # The smooth changes: each moving part carries its transition, the carry holds it still for one beat, reduced motion stills it.
        for sel, held, carried in cls.MOVING:
            for part in carried:
                if not re.search(rf"(?:^|,)\s*{part}\s", declared(rest, sel).get("transition", "")):
                    bad.append(f"{sel} changes in a jump: its transition does not carry {part} (issue #4)")
            if declared(rest, held).get("transition") != "none":
                bad.append(f"the carry cannot hold {sel} still: {held} needs transition: none (launch-safety.js LaunchSafetyMotion)")
            if declared(reduced, sel).get("transition") != "none":
                bad.append(f"prefers-reduced-motion does not still {sel}: the reduced block needs transition: none for it")
        return bad


class SwitchFaceCss:
    """How a switch shows its state (issue #753): the frame, the plate, the press that is not allowed, the words."""
    REDUCED = LaunchPanelCss.REDUCED
    TILE = LaunchPanelCss.TILE
    PLATE = ".launch-safety-plate"
    #: What every button of the page takes under the pointer (static/css/cards.css), whatever its own frame.
    HOVER = "button:hover"

    @classmethod
    def problems(cls, css, widest, room):
        rest, blocks = CssRules.split(css)
        reduced = "\n".join(text for query, text in blocks if query == cls.REDUCED)
        said = lambda state: declared(rest, f".launch-safety-switch{state}")  # noqa: E731
        order = [sel for sel, _ in CssRules.rules(rest)]
        place = lambda state: order.index(f".launch-safety-switch{state}") if f".launch-safety-switch{state}" in order else -1  # noqa: E731
        bad = []
        # The frame: the switch's colour, and never the grey one of a button under the pointer.
        tile = declared(rest, cls.TILE)
        if tile.get("border") != "1.5px solid var(--safety-tint)" or tile.get("border-radius") != "var(--ui-r1)":
            bad.append("the tile has no frame of its switch's colour: it needs border: 1.5px solid var(--safety-tint) and the radius --ui-r1 (issue #753)")
        if CssRules.specificity(cls.TILE) <= CssRules.specificity(cls.HOVER) or declared(rest, ".launch-safety-toggle").get("border"):
            bad.append("the frame turns grey under the pointer: cards.css `button:hover` outweighs a rule of one class")
        if said("").get("--safety-tint") != "var(--ui-build-engine)" or said(".is-power").get("--safety-tint") != "var(--ui-bad)":
            bad.append("the lock is not blue or the power is not red: --safety-tint is --ui-build-engine, and --ui-bad under is-power")
        # The plate: at the bottom and grey, at the top and coloured.
        plate, on = declared(rest, cls.PLATE), declared(rest, f".launch-safety-switch.is-on {cls.PLATE}")
        low, high = CssRules.px(plate.get("bottom")), CssRules.px(plate.get("height"))
        if plate.get("position") != "absolute" or low is None or high is None or on.get("bottom") != f"calc(100% - {low + high:g}px)":
            bad.append("the plate does not go from the bottom to the top, as far from the one as from the other: is-on needs bottom: calc(100% - its gap and its height)")
        if plate.get("background") != "var(--safety-plate)" or plate.get("border") != "2px solid var(--safety-plate)" or plate.get("box-sizing") != "border-box":
            bad.append("the plate is not of one colour: its background and its frame are --safety-plate, the frame inside its size")
        if "--ui-muted" not in said("").get("--safety-plate", "") or said(".is-on").get("--safety-plate") != "var(--safety-tint)":
            bad.append("the plate is not grey while off and of the switch's colour while on")
        # On its way and in trouble: the plate's colour and the words' go together, over the colour of a plate that is on.
        for state, colour in ((".is-moving", "var(--ui-busy)"), (".is-trouble", "var(--ui-bad)")):
            one = said(state)
            if one.get("--safety-plate") != colour or one.get("--safety-words") != colour:
                bad.append(f"{state} does not colour the plate and the words {colour}")
            if place(state) < place(".is-on"):
                bad.append(f"{state} stands before is-on, whose colour then lies over it: one weight, the later wins")
        if "launch-led-blink" not in declared(rest, f".launch-safety-switch.is-moving {cls.PLATE}").get("animation", ""):
            bad.append("the plate does not blink while starting or stopping: is-moving needs the blink")
        if declared(reduced, f".launch-safety-switch.is-moving {cls.PLATE}").get("animation") != "none":
            bad.append("prefers-reduced-motion leaves the plate blinking: the reduced block needs animation: none for it")
        if declared(rest, f".launch-safety-switch.is-trouble {cls.PLATE}").get("background") != "none":
            bad.append("the plate of «not answering» is solid, as of one that runs: is-trouble needs background: none (issue #753)")
        # A press that is not allowed: the tile faded, not the one on its way; no answer to the pointer.
        faded = declared(rest, ".launch-safety-switch:not(.is-live):not(.is-moving) > .launch-safety-toggle").get("opacity")
        if faded != ".5":
            bad.append("a tile that may not be pressed looks as one that may: not live and not on its way needs opacity: .5")
        hovers = [sel for sel, decl in CssRules.rules(rest) if ":hover" in sel and "launch-safety" in sel]
        if hovers != [".launch-safety-switch.is-live > .launch-safety-toggle:hover"]:
            bad.append(f"the tile answers the pointer where nothing may be pressed, or not at all: one rule of :hover, under is-live (found {hovers})")
        if declared(rest, f"{cls.TILE}:focus-visible").get("outline") != "2px solid var(--ui-act-strong)":
            bad.append("the keyboard on the tile is not seen: :focus-visible needs outline: 2px solid var(--ui-act-strong)")
        # The words: one property says their colour, so no rule can lie over another.
        coloured = [sel for sel, decl in CssRules.rules(rest) if "color" in decl and "launch-safety-state" in sel]
        if coloured != [".launch-safety-state"] or declared(rest, ".launch-safety-state").get("color") != "var(--safety-words)":
            bad.append(f"the words' colour has more than one home ({', '.join(coloured)}): «failed to start» came out green over its red; .launch-safety-state takes var(--safety-words) alone")
        if said("").get("--safety-words") != "var(--ui-muted)" or said(".is-good").get("--safety-words") != "var(--ui-good)":
            bad.append("the words are not grey, and green under is-good alone")
        # The label: one line, never broken inside a word, and room for the widest label.
        label = declared(rest, ".launch-safety-label")
        if label.get("white-space") != "nowrap" or label.get("overflow-wrap") == "anywhere" or label.get("word-break") in ("break-all", "break-word"):
            bad.append("the label can break inside a word or leave its line: .launch-safety-label needs white-space: nowrap and no overflow-wrap: anywhere — «Зафиксироват / ь» (issue #96)")
        if widest > room:
            bad.append(f"the widest label of the six languages ({widest:.1f} px) is wider than the narrowest room a label has ({room:.1f} px): it would be cut")
        # The line under the label: two lines at most, wrapped, not hyphenated by itself.
        line = declared(rest, ".launch-safety-state")
        if line.get("-webkit-line-clamp") != "2" or line.get("white-space") == "nowrap" or "ellipsis" in line.get("text-overflow", ""):
            bad.append("the line of what is happening now is not two lines at most, wrapped: a clamp of 2, no nowrap, no ellipsis — «put the assembly on a…» (the live page, 2026-11-15)")
        if line.get("hyphens") != "manual":
            bad.append("the line under the label hyphenates by itself: «можно зафик-сировать» where the word fitted the next line whole — hyphens: manual")
        return bad


class SwitchWords:
    """The switches' labels as they were measured in a browser on 2026-12-27 (Chrome on the stand at 1389 × 868, the owner's window; the
    label's own font, 600 12px): each on one line at the right of its tile — the lock's in 168 px, the power's in 136 px beside its ▸, the
    narrowest room a label has (ROOM). The lines under them are the path's words and are measured with them (scripts/test_js_launch_path.py
    PathWords). A label changed since needs measuring again (MEASURE_PROBE, pasted into the console of the machine page with a saved assembly
    shown), and the table here written anew with what it says."""
    KEYS = ("launchSafetyFix", "launchSafetyPower")
    #: The narrowest room a label has, px: the power switch's, beside its ▸.
    ROOM = 136.0
    MEASURED = {
        "en": [("Lock assembly", 87.3), ("Power", 36.5)],
        "ru": [("Зафиксировать", 95.5), ("Питание", 52.5)],
        "de": [("Fixieren", 46.8), ("Betrieb", 43.1)],
        "es": [("Fijar", 25.6), ("Encendido", 62.0)],
        "zh": [("固定配置", 49.0), ("电源", 24.5)],
        "ar": [("تثبيت التجميع", 71.4), ("التشغيل", 40.4)],
    }

    @classmethod
    def widest(cls):
        """The widest label measured, px."""
        return max(width for words in cls.MEASURED.values() for _, width in words)

    @staticmethod
    def table(code):
        """Every one-string line of a language file — the page's own words, not a copy of them that can drift."""
        out = {}
        for key, raw in re.findall(r'^  (\w+): (".*"),$', (ROOT / f"static/js/i18n/{code}.js").read_text(encoding="utf-8"), re.M):
            try:
                out[key] = json.loads(raw)
            except ValueError:
                continue
        return out

    @classmethod
    def changed(cls, tables):
        """[(language, key, now, measured)] of every label not as it was measured."""
        return [(code, key, tables[code].get(key), said) for code, words in cls.MEASURED.items() for key, (said, _) in zip(cls.KEYS, words)
                if tables[code].get(key) != said]


MEASURE_PROBE = r"""
// Pasted into the console of the machine page (the stand) with a saved assembly shown: the room each switch's label has, and each label of
// the six languages on one line in the label's own font.
const lb = document.querySelector('.launch-path-switch.is-power .launch-safety-label');
const rooms = [...document.querySelectorAll('.launch-path-switch .launch-safety-label')].map((el) => el.clientWidth), KEYS = %KEYS%, out = {};
for (const lang of ['en', 'ru', 'de', 'es', 'zh', 'ar']) {
  const dict = (await import(`/js/i18n/${lang}.js`)).default;
  out[lang] = KEYS.map((key) => {
    const box = Object.assign(document.createElement('span'), { lang, textContent: dict[key] });
    box.style.cssText = `position:absolute;left:-9999px;white-space:nowrap;font:${getComputedStyle(lb).font}`;
    document.body.appendChild(box);
    const width = box.getBoundingClientRect().width;
    box.remove();
    return [dict[key], Math.round(width * 10) / 10];
  });
}
JSON.stringify({ rooms, out })
""".replace("%KEYS%", json.dumps(list(SwitchWords.KEYS)))


GOOD = """/* the switch in the path */
.launch-safety-switch { --safety-tint: var(--ui-build-engine); --safety-plate: color-mix(in srgb, var(--ui-muted) 56%, var(--ui-well)); --safety-words: var(--ui-muted);
  display: flex; flex: 1 1 auto; align-items: center; gap: var(--ui-s2); min-width: 0; }
.launch-safety-switch.is-power { --safety-tint: var(--ui-bad); }
.launch-safety-switch.is-on { --safety-plate: var(--safety-tint); }
.launch-safety-switch.is-good { --safety-words: var(--ui-good); }
.launch-safety-switch.is-moving { --safety-plate: var(--ui-busy); --safety-words: var(--ui-busy); }
.launch-safety-switch.is-trouble { --safety-plate: var(--ui-bad); --safety-words: var(--ui-bad); }
.launch-safety-switch > .launch-safety-toggle { flex: none; width: 30px; height: 34px; min-height: 0; box-sizing: border-box; border: 1.5px solid var(--safety-tint);
  border-radius: var(--ui-r1); transition: background .16s ease, opacity .24s ease; }
.launch-safety-switch.is-live > .launch-safety-toggle:hover { background: color-mix(in srgb, var(--safety-tint) 18%, var(--ui-ground)); }
.launch-safety-switch > .launch-safety-toggle:focus-visible { outline: 2px solid var(--ui-act-strong); outline-offset: 2px; }
.launch-safety-switch:not(.is-live):not(.is-moving) > .launch-safety-toggle { opacity: .5; }
.launch-safety-plate { position: absolute; left: 4px; right: 4px; bottom: 4px; height: 12px; box-sizing: border-box; border: 2px solid var(--safety-plate);
  background: var(--safety-plate); transition: bottom .24s ease, background .24s ease, border-color .24s ease; }
.launch-safety-switch.is-on .launch-safety-plate { bottom: calc(100% - 16px); }
.launch-safety-switch.is-moving .launch-safety-plate { animation: launch-led-blink 1s ease-in-out infinite; }
.launch-safety-switch.is-trouble .launch-safety-plate { background: none; }
/* the words */
.launch-safety-words { display: grid; flex: 1 1 auto; gap: 1px; min-width: 0; }
.launch-safety-label { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.launch-safety-state { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; white-space: normal; color: var(--safety-words); overflow-wrap: anywhere; hyphens: manual;
  transition: color .24s ease; }
.launch-safety-switch.is-still > .launch-safety-toggle, .launch-safety-switch.is-still .launch-safety-plate, .launch-safety-switch.is-still .launch-safety-state { transition: none; }
@media (prefers-reduced-motion: reduce) {
  .launch-safety-switch > .launch-safety-toggle, .launch-safety-plate, .launch-safety-state { transition: none; }
  .launch-safety-switch.is-moving .launch-safety-plate { animation: none; }
}"""


def named(problems, old, new, *parts):
    assert old in GOOD, old
    got = problems(GOOD.replace(old, new))
    return len(got) >= 1 and all(any(part in line for line in got) for part in parts)


def test_panel():
    print("the switch in the path and its smooth changes — on a sample of its own:")
    check(LaunchPanelCss.problems(GOOD) == [], "a row, the tile of its own size, the words taking the rest, nothing of the old strip and of the old switch, every moving part carrying its transition, the carry holding still, reduced motion stilling all — no remarks")
    p = LaunchPanelCss.problems
    check(named(p, "display: flex; flex: 1 1 auto; align-items: center;", "display: flex; flex-direction: column; flex: 1 1 auto; align-items: center;", "not a row"),
          "negative: the switch a column again — its label over the tile, its line under it, as the old strip drew it — named")
    check(named(p, "flex: none; width: 30px;", "flex: 1; width: 30px;", "does not keep it"), "negative: the tile stretching with the row — named")
    check(named(p, "height: 34px; min-height: 0;", "height: 34px;", "does not keep it"), "negative: the 34 px and the padding every button of the page has — named")
    check(named(p, "width: 30px; height: 34px;", "width: 34px; height: 40px;", "30 × 34"), "negative: the size of the case of 2026-11-14 — named")
    check(named(p, ".launch-safety-words { display: grid; flex: 1 1 auto; gap: 1px; min-width: 0; }", ".launch-safety-words { display: grid; gap: 1px; }", "do not take the rest"),
          "negative: the words of their own width, past the row's end — named")
    for rule, part, what in ((".launch-safety { grid-column: 1; grid-row: 1 / span 2; display: grid; }", ".launch-safety", "the old column of switches"),
                             (".machine-build > .machine-build-shelf { grid-column: 2; grid-row: 2; }", "machine-build-shelf", "the old shelf's row"),
                             (".machine-build { display: grid; grid-template-columns: 196px minmax(0, 1fr); }", ".machine-build", "the old strip's grid"),
                             (".launch-safety-switch.is-row .launch-safety-toggle { width: 34px; }", "is-row", "a second form of the switch")):
        check(named(p, "/* the words */", rule, "old strip", part), f"negative: {what} back — named")
    for rule, what in ((".launch-safety-cover { background: var(--ui-line); }", "the cover"), (".launch-safety-led { background: var(--ui-good); }", "the lamp"),
                       (".launch-safety-switch.is-on .launch-safety-positions > :first-child { color: var(--ui-text); }", "the marks I and O"),
                       (".launch-safety-switch.is-active .launch-safety-state { color: var(--ui-good); }", "a class nobody writes now")):
        check(named(p, "/* the words */", rule, "switch of 2026-11-14 is left"), f"negative: {what} back — named (issue #753)")
    check(named(p, "background .16s ease, opacity .24s ease", "background .16s ease", "does not carry opacity"), "negative: the tile fades in a jump — named")
    for part in ("bottom", "background", "border-color"):
        check(named(p, "bottom .24s ease, background .24s ease, border-color .24s ease", ", ".join(f"{one} .24s ease" for one in ("bottom", "background", "border-color") if one != part), f"does not carry {part}"),
              f"negative: the plate's {part} jumps — named")
    check(named(p, "\n  transition: color .24s ease; }", " }", "does not carry color"), "negative: the words change their colour in a jump — named")
    check(named(p, ".launch-safety-switch.is-still > .launch-safety-toggle, .launch-safety-switch.is-still .launch-safety-plate, .launch-safety-switch.is-still .launch-safety-state { transition: none; }",
                ".launch-safety-switch.is-still .launch-safety-plate { transition: none; }", "cannot hold"),
          "negative: the carry has no still beat for the tile and the words — the old state would animate too — named")
    check(named(p, "  .launch-safety-switch > .launch-safety-toggle, .launch-safety-plate, .launch-safety-state { transition: none; }\n",
                "  .launch-safety-state { transition: none; }\n", "does not still"),
          "negative: reduced motion leaves the plate sliding — named")
    print("the switch (static/css/launch-safety.css, static/css/launch-path.css):")
    real = LaunchPanelCss.problems("\n".join((ROOT / "static" / "css" / name).read_text(encoding="utf-8") for name in ("launch-safety.css", "launch-path.css")))
    check(real == [], "the switch stands in the path in one form, and every state change runs smoothly" + (f" — {'; '.join(real)}" if real else ""))
    tokens = (ROOT / "static" / "css" / "ui.css").read_text(encoding="utf-8")
    check("--ui-safety-" not in tokens, "the two colours of the cover's stripes left with it: nothing else took them")


def test_face():
    print("how a switch shows its state (issue #753) — on a sample of its own:")
    p = lambda css: SwitchFaceCss.problems(css, SwitchWords.widest(), SwitchWords.ROOM)  # noqa: E731
    check(p(GOOD) == [], "the frame of its colour, the plate by is-on, amber on its way, hollow in trouble, the tile faded where nothing may be pressed, the words of one colour, the label whole on one line, the line in two at most — no remarks")
    check(named(p, "border: 1.5px solid var(--safety-tint);", "border: 1px solid var(--ui-line);", "no frame of its switch's colour"), "negative: a grey frame — named")
    check(named(p, ".launch-safety-switch > .launch-safety-toggle { flex: none;", ".launch-safety-toggle { flex: none;", "turns grey under the pointer"),
          "negative: the tile's rules of one class, under `button:hover` of cards.css — named (the draft of this very change)")
    check(named(p, ".launch-safety-switch.is-power { --safety-tint: var(--ui-bad); }", "", "the power is not red"), "negative: the power blue as the lock — named")
    check(named(p, ".launch-safety-switch.is-on .launch-safety-plate { bottom: calc(100% - 16px); }", "", "from the bottom to the top"), "negative: the plate stays at the bottom while on — named")
    check(named(p, "calc(100% - 16px)", "calc(100% - 12px)", "as far from the one as from the other"), "negative: the plate at the top's very edge — named")
    check(named(p, ".launch-safety-switch.is-on { --safety-plate: var(--safety-tint); }", ".launch-safety-switch.is-on { }", "grey while off"), "negative: the plate grey while on — named")
    check(named(p, "--safety-plate: var(--ui-busy); --safety-words: var(--ui-busy);", "--safety-plate: var(--safety-tint); --safety-words: var(--ui-good);", ".is-moving does not colour"),
          "negative: starting and stopping coloured as running — named")
    check(named(p, ".launch-safety-switch.is-on { --safety-plate: var(--safety-tint); }\n.launch-safety-switch.is-good { --safety-words: var(--ui-good); }\n.launch-safety-switch.is-moving { --safety-plate: var(--ui-busy); --safety-words: var(--ui-busy); }",
                ".launch-safety-switch.is-good { --safety-words: var(--ui-good); }\n.launch-safety-switch.is-moving { --safety-plate: var(--ui-busy); --safety-words: var(--ui-busy); }\n.launch-safety-switch.is-on { --safety-plate: var(--safety-tint); }",
                ".is-moving stands before is-on"),
          "negative: a starting switch red as one that runs, its rule before is-on — named")
    check(named(p, ".launch-safety-switch.is-moving .launch-safety-plate { animation: launch-led-blink 1s ease-in-out infinite; }", "", "does not blink"), "negative: nothing moves while it starts — named")
    check(named(p, "  .launch-safety-switch.is-moving .launch-safety-plate { animation: none; }\n", "", "leaves the plate blinking"), "negative: reduced motion still blinking — named")
    check(named(p, ".launch-safety-switch.is-trouble .launch-safety-plate { background: none; }", "", "is solid, as of one that runs"), "negative: «not answering» drawn as running — named")
    check(named(p, ".launch-safety-switch:not(.is-live):not(.is-moving) > .launch-safety-toggle { opacity: .5; }", "", "looks as one that may"), "negative: nothing says a press is not allowed — named")
    check(named(p, ":not(.is-live):not(.is-moving) >", ":not(.is-live) >", "looks as one that may"), "negative: a stopping switch faded, its blink hardly seen — named")
    check(named(p, ".launch-safety-switch.is-live > .launch-safety-toggle:hover", ".launch-safety-switch > .launch-safety-toggle:hover", "answers the pointer where nothing may be pressed"),
          "negative: a shut tile lit under the pointer — named")
    check(named(p, ".launch-safety-switch > .launch-safety-toggle:focus-visible { outline: 2px solid var(--ui-act-strong); outline-offset: 2px; }", "", "the keyboard on the tile is not seen"),
          "negative: the keyboard's place not drawn — named")
    check(named(p, "/* the words */", ".launch-safety-switch.is-power.is-good .launch-safety-state { color: var(--ui-good); }", "more than one home"),
          "negative: a second rule for the words' colour, heavier than the red one — named (the draft of this very change)")
    check(named(p, ".launch-safety-switch.is-good { --safety-words: var(--ui-good); }", "", "green under is-good alone"), "negative: «ready to start» grey — named")
    check(named(p, "--safety-words: var(--ui-muted);", "--safety-words: var(--ui-good);", "are not grey"), "negative: every line green — named")
    check(named(p, "overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }", "overflow: hidden; overflow-wrap: anywhere; }", "break inside a word", "Зафиксироват"),
          "negative: the label wrapping under overflow-wrap: anywhere — named (issue #96 itself)")
    check(SwitchFaceCss.problems(GOOD, 140.0, SwitchWords.ROOM) and any("wider than the narrowest room" in line for line in SwitchFaceCss.problems(GOOD, 140.0, SwitchWords.ROOM)),
          f"negative: a label wider than the power's room (140 px against {SwitchWords.ROOM:g}) — named")
    check(named(p, "-webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; white-space: normal;", "overflow: hidden; white-space: nowrap; text-overflow: ellipsis;", "two lines at most"),
          "negative: the line cut on one line by an ellipsis — named (the live page, 2026-11-15)")
    check(named(p, "overflow-wrap: anywhere; hyphens: manual;", "overflow-wrap: anywhere; hyphens: auto;", "hyphenates by itself"),
          "negative: the line hyphenated by itself — named")
    print("how a switch shows its state (static/css/launch-safety.css):")
    real = p((ROOT / "static" / "css" / "launch-safety.css").read_text(encoding="utf-8"))
    check(real == [], "the frame, the plate, the faded tile, the words of one colour, the label whole on one line and the line in two at most, as the owner chose on 2026-12-27" + (f" — {'; '.join(real)}" if real else ""))


def test_words():
    print("the switches' labels, as measured in a browser (issue #96: no label cut or broken in any of the six languages):")
    tables = {code: SwitchWords.table(code) for code in SwitchWords.MEASURED}
    changed = SwitchWords.changed(tables)
    check(not changed, f"every label of the six languages is the one measured to fit its room on one line (the widest {SwitchWords.widest():.1f} px of {SwitchWords.ROOM:g})"
          + (f" — changed since: {changed}; measure them again (MEASURE_PROBE) and write MEASURED anew" if changed else ""))
    moved = {code: dict(tables[code], launchSafetyFix="Зафиксировать ещё раз") for code in tables}
    check(SwitchWords.changed(moved) != [], "negative: a label changed without being measured again is named")
    check(len(SwitchWords.MEASURED) == 6 and all(len(words) == len(SwitchWords.KEYS) for words in SwitchWords.MEASURED.values()),
          "six languages, both labels in each")


test_panel()
test_face()
test_words()
print()
if _fail:
    print(f"FAILED ({len(_fail)}):")
    for m in _fail:
        print("  - " + m)
    sys.exit(1)
print("launch panel css snapshot holds")
