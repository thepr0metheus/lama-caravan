#!/usr/bin/env python3
"""Value snapshot: the launch path's two switches — one form, their state changes running smoothly (issue #4), each showing its state as
the owner chose it (issues #87 and #96, variant Г) — static/css/launch-safety.css.

The switch in the path (issue #104, the owner's form 2 «Путь сбоку», the mockup's size "xs"): the old strip stood the two switches in a
column of their own beside the steps, their label over the case and their line under it, the case stretched to meet the engine shelf's
bottom line (issue #4). The strip is gone, and with it that column, its grid and the shelf it met; the switch has one form —

  - a row (`display: flex`, `align-items: center`): the case and, at its right, its words;
  - the case keeps its size (`flex: none`, a width and a height in px — 34 × 40), whatever the words beside it say;
  - the words take the rest of the row and may shrink to it (`.launch-safety-words`: `flex: 1 1 auto`, `min-width: 0`);
  - no rule of the old strip is left: the switches' column (`.launch-safety`), its grid (`.machine-build`), the shelf's row, a second
    form (`.is-row`) — the page writes none of them.

  the smooth changes (issue #4)
  - the ready/busy blur (`.launch-safety-toggle` filter), the lever's place and glow (bottom, box-shadow), the cover
    (transform), the LED (background) and the running circuit (opacity) each carry a transition;
  - the circuit is hidden by `opacity: 0`, not `display: none`, so it can fade in and out;
  - a drawing that replaces the switches holds their transitions still for one beat (`is-still`) while the old state takes
    hold, then releases into the new (launch-safety.js LaunchSafetyMotion) — the transition runs instead of jumping;
  - `prefers-reduced-motion: reduce` stills every one of them.

The owner, 2026-11-14 (issue #87, variant Г; issue #96): the state is drawn from launch-switch-state.js SwitchState —

  - the marks I and O stand BESIDE the lever's track (the lever ends short of them) and the mark of the lever's side is the lit
    one, by `is-on`: under the lever, the lever covered its own mark and a locked switch read «O»;
  - the cover lifts under `is-open`; the power's cover is grey by default and red and white only under `is-armed` (a press
    would start or stop) — it wore its stripes while there was nothing to press;
  - the lamp: green under `is-active`, amber and blinking under `is-moving` (starting, stopping), red under `is-trouble`; still
    under reduced motion;
  - the label stands on one line (`white-space: nowrap`) and never breaks inside a word (no `overflow-wrap: anywhere`: «Зафиксироват /
    ь», issue #96): the widest label of the six languages fits the narrowest room a label has — measured in a browser (MEASURED below);
  - the line of what is happening now takes two lines at most (a clamp of two), wrapped, and is not hyphenated by itself (`hyphens:
    manual`): hyphenation cut «можно зафик-сировать» where the word fitted the next line whole. Two lines hold every line of the six
    languages — measured on the stand by scripts/test_js_launch_path.py (PathWords), with the path's other words.

Each claim has a positive and a negative pin. A browser is not in CI, so the stylesheet is read from its text
(scripts/_css_rules.py); the labels of the six languages were measured on the stand (Chrome at 1389 × 868, 2026-11-15) with the probe
in MEASURE_PROBE.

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
    #: The parts whose transition the reduced-motion block must still.
    MOVING = (".launch-safety-cover", ".launch-safety-lever", ".launch-safety-toggle", ".launch-safety-led", ".launch-safety-circuit",
              ".launch-safety-positions > span", ".launch-safety-state")
    #: What the old strip's column of switches was laid by (issue #4) — none of it is written by the page since issue #104.
    STRIP = (re.compile(r"(^|[\s>,])\.launch-safety(?![\w-])"), re.compile(r"^\.machine-build$"),
             re.compile(r"\.machine-build-shelf(?![\w-])"), re.compile(r"\.is-row(?![\w-])"))

    @classmethod
    def problems(cls, css):
        rest, blocks = CssRules.split(css)
        reduced = "\n".join(text for query, text in blocks if query == cls.REDUCED)
        bad = []
        # The switch in the path: a row, the case of its own size, the words taking the rest.
        switch, case, words = declared(rest, ".launch-safety-switch"), declared(rest, ".launch-safety-case"), declared(rest, ".launch-safety-words")
        if switch.get("display") != "flex" or switch.get("align-items") != "center" or switch.get("flex-direction", "row") != "row":
            bad.append("the switch is not a row: .launch-safety-switch needs display: flex and align-items: center — its case, and its words at its right (issue #104)")
        if case.get("flex") != "none" or CssRules.px(case.get("width", "")) is None or CssRules.px(case.get("height", "")) is None:
            bad.append("the case does not keep its size: .launch-safety-case needs flex: none and a width and a height in px — the words beside it would squeeze it")
        if words.get("flex") != "1 1 auto" or words.get("min-width") != "0":
            bad.append("the words do not take the rest of the row: .launch-safety-words needs flex: 1 1 auto and min-width: 0")
        left = [sel for sel, _ in CssRules.rules(css) if any(pattern.search(sel) for pattern in cls.STRIP)]
        if left:
            bad.append(f"a rule of the old strip is left ({', '.join(left)}): its column of switches, its grid and its shelf are gone, and the switch has one form (issue #104)")
        # The smooth changes: each moving part carries its transition.
        for sel, part in ((".launch-safety-toggle", "filter"), (".launch-safety-lever", "bottom"), (".launch-safety-lever", "box-shadow"),
                          (".launch-safety-cover", "transform"), (".launch-safety-led", "background"), (".launch-safety-circuit", "opacity"),
                          (".launch-safety-positions > span", "color"), (".launch-safety-state", "color")):
            if part not in declared(rest, sel).get("transition", ""):
                bad.append(f"{sel} changes in a jump: its transition does not carry {part} (issue #4)")
        if declared(rest, ".launch-safety-circuit").get("opacity") != "0":
            bad.append("the running circuit cannot fade: .launch-safety-circuit needs opacity: 0 at rest (not display: none, which cannot transition)")
        if declared(rest, ".launch-safety-switch.is-power.is-active .launch-safety-circuit").get("opacity") != "1":
            bad.append("the running circuit does not come up when active: the is-power.is-active rule needs opacity: 1")
        # The carry holds the transitions still for one beat, then releases.
        for part in cls.MOVING:
            if declared(rest, f".launch-safety-switch.is-still {part}").get("transition") != "none":
                bad.append(f"the carry cannot hold {part} still: .launch-safety-switch.is-still {part} needs transition: none (launch-safety.js LaunchSafetyMotion)")
        # Reduced motion stills every one of them.
        for part in cls.MOVING:
            if declared(reduced, part).get("transition") != "none":
                bad.append(f"prefers-reduced-motion does not still {part}: the reduced block needs transition: none for it")
        return bad


class SwitchFaceCss:
    """How a switch shows its state (issue #87, variant Г; issue #96): the marks, the cover, the lamp, the label, the line."""
    REDUCED = LaunchPanelCss.REDUCED

    @classmethod
    def problems(cls, css, widest, room):
        rest, blocks = CssRules.split(css)
        reduced = "\n".join(text for query, text in blocks if query == cls.REDUCED)
        bad = []
        # The marks beside the lever's track, the lit one by the lever's side.
        marks, lever = declared(rest, ".launch-safety-positions"), declared(rest, ".launch-safety-lever")
        right, wide, lever_right = CssRules.px(marks.get("right")), CssRules.px(marks.get("width")), CssRules.px(lever.get("right"))
        if "inset" in marks or right is None or wide is None or lever_right is None or lever_right < right + wide:
            bad.append("the marks are not beside the lever's track: .launch-safety-positions needs its own right and width, and the lever "
                       "must end short of them (its right ≥ theirs + their width) — under the lever it covered its own mark, and a locked switch read «O» (issue #87)")
        lit = [".launch-safety-switch.is-on .launch-safety-positions > :first-child", ".launch-safety-switch:not(.is-on) .launch-safety-positions > :last-child"]
        if any(declared(rest, sel).get("color") != "var(--ui-text)" for sel in lit):
            bad.append("the mark of the lever's side is not the lit one: is-on lights I, its absence O (issue #87)")
        # The cover: lifted when open, grey with a lock while a press is not allowed, red and white only while the power may be pressed.
        if declared(rest, ".launch-safety-switch.is-open .launch-safety-cover").get("transform") != "scaley(.055)":
            bad.append("the cover does not lift when the switch is open: .launch-safety-switch.is-open .launch-safety-cover needs transform: scaleY(.055)")
        if any(".is-ready" in sel for sel, _ in CssRules.rules(rest)):
            bad.append("a rule of is-ready is left: the state is drawn by is-open, is-live and the lamp's classes now (launch-safety.js LaunchSafety.CLASSES)")
        calm = declared(rest, ".launch-safety-switch.is-power .launch-safety-cover").get("background", "")
        armed = declared(rest, ".launch-safety-switch.is-power.is-armed .launch-safety-cover").get("background", "")
        if "--ui-safety-red" in calm or "--ui-safety-red" not in armed:
            bad.append("the power's cover is striped red and white while a press is not allowed: grey by default, the stripes only under is-armed (issue #87)")
        # The lamp: green, amber and blinking, red; still under reduced motion.
        led = lambda state: declared(rest, f".launch-safety-switch.{state} .launch-safety-led")  # noqa: E731
        if led("is-active").get("background") != "var(--ui-good)":
            bad.append("the lamp is not green while the switch is on: is-active needs background: var(--ui-good)")
        if led("is-moving").get("background") != "var(--ui-busy)" or "launch-led-blink" not in led("is-moving").get("animation", ""):
            bad.append("the lamp does not blink amber while starting or stopping: is-moving needs background: var(--ui-busy) and the blink (issue #87)")
        if led("is-trouble").get("background") != "var(--ui-bad)":
            bad.append("the lamp is not red in trouble: is-trouble needs background: var(--ui-bad)")
        if declared(reduced, ".launch-safety-switch.is-moving .launch-safety-led").get("animation") != "none":
            bad.append("prefers-reduced-motion leaves the amber lamp blinking: the reduced block needs animation: none for it")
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
    """The switches' labels as they were measured in a browser on 2026-11-15 (Chrome on the stand at 1389 × 868, the owner's window; the
    label's own font, 600 12px): each on one line at the right of its case — the lock's in 164 px, the power's in 132 px beside its ▸, the
    narrowest room a label has (ROOM). The lines under them are the path's words and are measured with them (scripts/test_js_launch_path.py
    PathWords). A label changed since needs measuring again (MEASURE_PROBE, pasted into the console of the machine page with a saved assembly
    shown), and the table here written anew with what it says."""
    KEYS = ("launchSafetyFix", "launchSafetyPower")
    #: The narrowest room a label has, px: the power switch's, beside its ▸.
    ROOM = 132.0
    MEASURED = {
        "en": [("Lock assembly", 87.3), ("Power", 36.5)],
        "ru": [("Зафиксировать", 95.5), ("Питание", 52.4)],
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
.launch-safety-switch { --safety-tint: var(--ui-build-engine); display: flex; flex: 1 1 auto; align-items: center; gap: var(--ui-s2); min-width: 0; }
.launch-safety-case { position: relative; flex: none; width: 34px; height: 40px; }
.launch-safety-words { display: grid; flex: 1 1 auto; gap: 1px; min-width: 0; }
.launch-safety-label { display: block; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
/* the smooth changes */
.launch-safety-toggle { transition: filter .24s ease; }
.launch-safety-positions { position: absolute; top: 2px; bottom: 2px; right: 1px; width: 8px; }
.launch-safety-positions > span { transition: color .24s ease; }
.launch-safety-switch.is-on .launch-safety-positions > :first-child, .launch-safety-switch:not(.is-on) .launch-safety-positions > :last-child { color: var(--ui-text); }
.launch-safety-lever { right: 11px; transition: bottom .24s ease, box-shadow .24s ease; }
.launch-safety-cover { transition: transform .32s ease; }
.launch-safety-switch.is-open .launch-safety-cover { transform: scaleY(.055); }
.launch-safety-switch.is-power .launch-safety-cover { background: repeating-linear-gradient(135deg, var(--ui-line-strong) 0 9px, var(--ui-well) 9px 18px); }
.launch-safety-switch.is-power.is-armed .launch-safety-cover { background: repeating-linear-gradient(135deg, var(--ui-safety-red) 0 9px, var(--ui-safety-white) 9px 18px); }
.launch-safety-state { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; white-space: normal; overflow-wrap: anywhere; hyphens: manual; transition: color .24s ease; }
.launch-safety-led { transition: background .24s ease, box-shadow .24s ease; }
.launch-safety-switch.is-active .launch-safety-led { background: var(--ui-good); }
.launch-safety-switch.is-moving .launch-safety-led { background: var(--ui-busy); animation: launch-led-blink 1s ease-in-out infinite; }
.launch-safety-switch.is-trouble .launch-safety-led { background: var(--ui-bad); }
.launch-safety-circuit { position: absolute; opacity: 0; transition: opacity .24s ease; }
.launch-safety-switch.is-power.is-active .launch-safety-circuit { opacity: 1; }
.launch-safety-switch.is-still .launch-safety-lever, .launch-safety-switch.is-still .launch-safety-cover, .launch-safety-switch.is-still .launch-safety-toggle,
.launch-safety-switch.is-still .launch-safety-led, .launch-safety-switch.is-still .launch-safety-circuit, .launch-safety-switch.is-still .launch-safety-positions > span,
.launch-safety-switch.is-still .launch-safety-state { transition: none; }
@media (prefers-reduced-motion: reduce) {
  .launch-safety-cover, .launch-safety-lever, .launch-safety-toggle, .launch-safety-led, .launch-safety-circuit, .launch-safety-positions > span, .launch-safety-state { transition: none; }
  .launch-safety-switch.is-moving .launch-safety-led { animation: none; }
}"""


def named(problems, old, new, *parts):
    assert old in GOOD, old
    got = problems(GOOD.replace(old, new))
    return len(got) >= 1 and all(any(part in line for line in got) for part in parts)


def test_panel():
    print("the switch in the path and its smooth changes — on a sample of its own:")
    check(LaunchPanelCss.problems(GOOD) == [], "a row, the case of its own size, the words taking the rest, nothing of the old strip, every moving part carrying its transition, the carry holding still, reduced motion stilling all — no remarks")
    p = LaunchPanelCss.problems
    check(named(p, "display: flex; flex: 1 1 auto; align-items: center;", "display: flex; flex-direction: column; flex: 1 1 auto; align-items: center;", "not a row"),
          "negative: the switch a column again — its label over the case, its line under it, as the old strip drew it — named")
    check(named(p, ".launch-safety-case { position: relative; flex: none; width: 34px;", ".launch-safety-case { position: relative; flex: 1; width: 34px;", "does not keep its size"),
          "negative: the case stretching with the row, as it stretched to the old shelf's line — named")
    check(named(p, ".launch-safety-words { display: grid; flex: 1 1 auto; gap: 1px; min-width: 0; }", ".launch-safety-words { display: grid; gap: 1px; }", "do not take the rest"),
          "negative: the words of their own width, past the row's end — named")
    check(named(p, ".launch-safety-led { transition:", ".launch-safety { grid-column: 1; grid-row: 1 / span 2; display: grid; }\n.launch-safety-led { transition:", "old strip", ".launch-safety"),
          "negative: the old column of switches back — named")
    check(named(p, ".launch-safety-led { transition:", ".machine-build > .machine-build-shelf { grid-column: 2; grid-row: 2; }\n.launch-safety-led { transition:", "old strip", "machine-build-shelf"),
          "negative: the old shelf's row back — named")
    check(named(p, ".launch-safety-led { transition:", ".machine-build { display: grid; grid-template-columns: 196px minmax(0, 1fr); }\n.launch-safety-led { transition:", "old strip", ".machine-build"),
          "negative: the old strip's grid back — named")
    check(named(p, ".launch-safety-led { transition:", ".launch-safety-switch.is-row .launch-safety-case { width: 34px; }\n.launch-safety-led { transition:", "old strip", "is-row"),
          "negative: a second form of the switch back — named")
    check(named(p, ".launch-safety-toggle { transition: filter .24s ease; }", ".launch-safety-toggle { }", "does not carry filter"),
          "negative: the ready/busy blur changes in a jump — named")
    check(named(p, "right: 11px; transition: bottom .24s ease, box-shadow .24s ease; }", "right: 11px; transition: bottom .24s ease; }", "does not carry box-shadow"),
          "negative: the lever's active glow jumps — named")
    check(named(p, ".launch-safety-positions > span { transition: color .24s ease; }", ".launch-safety-positions > span { }", "does not carry color"),
          "negative: the lit mark changes in a jump — named")
    check(named(p, ".launch-safety-circuit { position: absolute; opacity: 0; transition: opacity .24s ease; }", ".launch-safety-circuit { position: absolute; display: none; }", "cannot fade"),
          "negative: the circuit hidden by display: none cannot fade — named")
    check(named(p, ".launch-safety-switch.is-still .launch-safety-led, .launch-safety-switch.is-still .launch-safety-circuit, .launch-safety-switch.is-still .launch-safety-positions > span,\n.launch-safety-switch.is-still .launch-safety-state { transition: none; }",
                ".launch-safety-switch.is-still .launch-safety-led { transition: none; }", "cannot hold"),
          "negative: the carry has no still beat for the circuit, the marks and the line — the old state would animate too — named")
    check(named(p, ".launch-safety-cover, .launch-safety-lever, .launch-safety-toggle, .launch-safety-led, .launch-safety-circuit, .launch-safety-positions > span, .launch-safety-state { transition: none; }",
                ".launch-safety-cover, .launch-safety-lever { transition: none; }", "does not still"),
          "negative: reduced motion leaves the toggle/LED/circuit/marks/line moving — named")
    print("the switch (static/css/launch-safety.css, static/css/launch-path.css):")
    real = LaunchPanelCss.problems("\n".join((ROOT / "static" / "css" / name).read_text(encoding="utf-8") for name in ("launch-safety.css", "launch-path.css")))
    check(real == [], "the switch stands in the path in one form, and every state change runs smoothly" + (f" — {'; '.join(real)}" if real else ""))


def test_face():
    print("how a switch shows its state (issues #87, #96) — on a sample of its own:")
    p = lambda css: SwitchFaceCss.problems(css, SwitchWords.widest(), SwitchWords.ROOM)  # noqa: E731
    check(p(GOOD) == [], "the marks beside the track, the lit one by is-on, the cover by is-open and is-armed, the lamp's three colours, the label whole on one line, the line in two at most — no remarks")
    check(named(p, ".launch-safety-positions { position: absolute; top: 2px; bottom: 2px; right: 1px; width: 8px; }", ".launch-safety-positions { position: absolute; inset: 2px 0; }", "not beside the lever's track", "read «O»"),
          "negative: the marks under the lever again (inset 2px 0) — the lever covers its own mark — named (the bug itself)")
    check(named(p, ".launch-safety-lever { right: 11px;", ".launch-safety-lever { right: 3px;", "not beside the lever's track"),
          "negative: the lever runs over the marks (right 3px) — named")
    check(named(p, ".launch-safety-switch.is-on .launch-safety-positions > :first-child, .launch-safety-switch:not(.is-on) .launch-safety-positions > :last-child",
                ".launch-safety-switch:not(.is-on) .launch-safety-positions > :first-child, .launch-safety-switch.is-on .launch-safety-positions > :last-child", "not the lit one"),
          "negative: the opposite mark lit — a switch at I reads «O» — named")
    check(named(p, ".launch-safety-switch.is-open .launch-safety-cover", ".launch-safety-switch.is-ready .launch-safety-cover", "does not lift", "is-ready is left"),
          "negative: the cover still lifts by is-ready — named twice")
    check(named(p, "var(--ui-line-strong) 0 9px, var(--ui-well) 9px 18px", "var(--ui-safety-red) 0 9px, var(--ui-safety-white) 9px 18px", "striped red and white while a press is not allowed"),
          "negative: the power's cover striped while nothing may be pressed — named (the bug itself)")
    check(named(p, ".launch-safety-switch.is-power.is-armed .launch-safety-cover { background: repeating-linear-gradient(135deg, var(--ui-safety-red) 0 9px, var(--ui-safety-white) 9px 18px); }", "", "striped red and white"),
          "negative: no stripes at all, even when the power may be pressed — named")
    check(named(p, ".launch-safety-switch.is-moving .launch-safety-led { background: var(--ui-busy); animation: launch-led-blink 1s ease-in-out infinite; }",
                ".launch-safety-switch.is-moving .launch-safety-led { background: var(--ui-good); }", "does not blink amber"),
          "negative: starting and stopping lit green, as running — named (the bug itself: the lamp was green while it loaded)")
    check(named(p, ".launch-safety-switch.is-trouble .launch-safety-led { background: var(--ui-bad); }", "", "not red in trouble"),
          "negative: a broken cell's lamp left grey — named")
    check(named(p, "  .launch-safety-switch.is-moving .launch-safety-led { animation: none; }\n", "", "leaves the amber lamp blinking"),
          "negative: reduced motion still blinking — named")
    check(named(p, "overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }", "overflow: hidden; overflow-wrap: anywhere; }", "break inside a word", "Зафиксироват"),
          "negative: the label wrapping under overflow-wrap: anywhere — named (issue #96 itself)")
    check(SwitchFaceCss.problems(GOOD, 140.0, SwitchWords.ROOM) and any("wider than the narrowest room" in line for line in SwitchFaceCss.problems(GOOD, 140.0, SwitchWords.ROOM)),
          "negative: a label wider than the power's room (140 px against 132) — named")
    check(named(p, "-webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; white-space: normal;", "overflow: hidden; white-space: nowrap; text-overflow: ellipsis;", "two lines at most"),
          "negative: the line cut on one line by an ellipsis — named (the live page, 2026-11-15)")
    check(named(p, "overflow-wrap: anywhere; hyphens: manual;", "overflow-wrap: anywhere; hyphens: auto;", "hyphenates by itself"),
          "negative: the line hyphenated by itself — named")
    print("how a switch shows its state (static/css/launch-safety.css):")
    real = p((ROOT / "static" / "css" / "launch-safety.css").read_text(encoding="utf-8"))
    check(real == [], "the marks, the cover, the lamp, the label whole on one line and the line in two at most, as variant Г draws them" + (f" — {'; '.join(real)}" if real else ""))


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
