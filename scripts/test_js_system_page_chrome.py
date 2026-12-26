#!/usr/bin/env python3
"""The page /system in a real Chrome, seen and pressed (issue #768; the owner's choices of 2026-12-25, «1 · Строки» and «1 · Выключатели»).

What each row says and what each press sends is held in node (test_js_system_*.py, test_js_free_space.py). Here is what an eye and a hand meet, on the page itself over
the made-up caravan of those tests (_js_system.mjs), in every state _js_system_serve.mjs names: quiet, names as long as people give them, many machines, everything
broken, an install under way, nothing at all, nothing read, the settings' files not read, somebody who may only look.

`--only eye`: windows 340, 660, 930 and 1440 px wide, in six languages, every row opened, in both themes:
  * the page is no wider than the window; a word, a field and a button stand inside their row, none is cut and none stands on another;
  * no name of a key, no place of a word and no «undefined» is on the page; a phrase of an Arabic page is read its own way;
  * words stand out from their ground by 4.5 to 1; under a finger a control is 24 px high and wide at the least;
  * the keyboard goes over the rows there and back: what it comes to is in sight with the ring round it.
`--only windows`: the same of what a press opens, at the same widths and in the same languages: every choice of a right, the forms, the window «Free up space» with its question
  and with what came of it, the windows of a password and of a token, and the page's own questions: each stands inside the screen with its buttons in sight. A box of which only
  a part is ticked is told from an empty and from a full one by its picture, at every width and in both themes.
`--only hand`: one person's way, by the mouse, by the keys and with a finger:
  * the whole line opens a row and shuts it, a button on it does not, and words marked with the mouse stay marked;
  * Tab goes from a name to what is under it, Enter opens, Space turns a switch, and the keyboard stays where it was when the page is drawn anew;
  * what is typed outlives the page's reading; Esc shuts a window and a question, and the keyboard is back on the button that opened it;
  * the address of a row opens it below the head of the page; a finger opens a row and turns a switch.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_system_page_chrome.py [--only eye|windows|hand] [--shots DIR]
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from _page_in_chrome import LANGUAGES  # noqa: E402
from _system_in_chrome import SystemInChrome, SystemServer  # noqa: E402
from test_js_engine_moves_chrome import EYE as LINES_EYE  # noqa: E402
from test_js_engine_moves_chrome import Person, Walk, main  # noqa: E402
from test_js_engine_rows_chrome import EYE as WINDOWS_EYE  # noqa: E402

ROWS = ("caravan", "scouts", "disk", "driver", "people", "agents", "settings")

#: What the test reads off the page, beside what the tests of /engines do.
EYE = r"""
Object.assign(window.eye, {
  // Elements of `home` a person sees that hold words of their own, or are a control.
  parts: (home) => eye.all("*", home).filter((el) => !el.closest("svg") && el.checkVisibility() && (el.matches("input, button, select, a, .disk-bar") || [...el.childNodes].some((one) => one.nodeType === 3 && one.data.trim()))),
  // What of `home` stands out of its place, in words.
  place(home, holds) {
    const bad = [], edge = eye.box(home);
    if (document.documentElement.scrollWidth > innerWidth) bad.push(`the page is ${document.documentElement.scrollWidth - innerWidth} px wider than the window`);
    for (const el of eye.parts(home)) {
      const r = eye.box(el), look = getComputedStyle(el);
      if (r.width && (r.left < edge.left - 1 || r.right > edge.right + 1)) bad.push(`«${eye.said(el)}» goes ${Math.round(Math.max(edge.left - r.left, r.right - edge.right))} px out of ${home.dataset.tId || home.className}`);
      if (el.clientWidth && el.scrollWidth > el.clientWidth + 1 && !el.matches("input, pre, .ui-switch")) bad.push(`«${eye.said(el)}» is cut: ${el.scrollWidth} px of words in ${el.clientWidth}`);
      if (el.matches("button") && el.scrollHeight > el.clientHeight + 1 && look.overflowY !== "visible") bad.push(`«${eye.said(el)}» is cut below`);
    }
    for (const one of eye.all(holds, home).filter((el) => el.checkVisibility())) eye.apart(eye.own(one), bad);
    return bad;
  },
  HOLDS: ".sys-line, .sys-facts > div, .sys-list > li, .sys-buttons, .sys-acts, .sys-chips, .sys-rights > li, .sys-journal > li, .disk-legend > li, .agent-token, .sys-add, .agent-line, .agent-finds, .agent-finds li, .sys-part, .sys-picker, .sys-body, .free-list li, .free-tools, .free-foot, .sys-row",
  rows: () => eye.all(".sys-row").flatMap((row) => eye.place(row, eye.HOLDS)),
  // A state said in a column so narrow that it is a pole of single words.
  poles: () => eye.all(".sys-state, .sys-right-where, .sys-event, .sys-facts dd").filter((el) => el.checkVisibility() && eye.box(el).width < 118 && el.innerText.length > 24).map((el) => `«${eye.said(el)}» stands in ${Math.round(eye.box(el).width)} px`),
  // A choice of a form that is wider than the fields beside it.
  fields: () => eye.all(".sys-add").flatMap((form) => {
    const [choice, field] = ["select", "input"].map((what) => Math.round(Math.max(0, ...eye.all(`:scope > ${what}`, form).map((el) => eye.box(el).width))));
    return choice > field + 1 ? [`a choice of ${choice} px beside fields of ${field}`] : [];
  }),
  // What is no word: the name of a key, the place of a word that was not given, a value that is none.
  raw(home) {
    const said = [document.querySelector(home).innerText, ...eye.all(`${home} :is([title], [aria-label], [placeholder])`).flatMap((el) => ["title", "aria-label", "placeholder"].map((name) => el.getAttribute(name) || ""))];
    return said.flatMap((words) => words.match(/\{[a-zA-Z]\w*\}|\bundefined\b|\bNaN\b|\[object|\bsys[A-Z]\w+|\bagentAct\w*/g) || []);
  },
  // A phrase of an Arabic page keeps its own direction: each element with Arabic words says so.
  ways: (home) => eye.all(`${home} *`).filter((el) => el.checkVisibility() && !el.matches("option, input, textarea") && [...el.childNodes].some((one) => one.nodeType === 3 && /[\u0600-\u06ff]/.test(one.data)) && !/plaintext|isolate/.test(getComputedStyle(el).unicodeBidi)).map(eye.said),
  // What a person comes to in `home`, one by one.
  reached: (home) => eye.all(`${home} :is(button, input, select, a[href], [tabindex="0"])`).filter((el) => el.checkVisibility() && !el.disabled),
  // A control a finger does not find: with its label it is less than 24 px, and what is drawn less than that does not answer 11 px from its middle. The name of a row is no less
  // than its line, which is pressed whole.
  small(home) {
    const bad = [], less = ({ width, height }) => width < 24 || height < 24;
    if (!matchMedia("(pointer: coarse)").matches) bad.push("the page does not know of a finger");
    for (const el of eye.reached(home).filter((one) => !one.closest(".sys-name") && less(eye.box(one.closest("label") || one)))) {
      el.scrollIntoView({ block: "center" });
      const r = eye.box(el), x = r.left + r.width / 2, y = r.top + r.height / 2;
      if (![[x - 11, y], [x + 11, y], [x, y - 11], [x, y + 11]].every((at) => el.contains(document.elementFromPoint(...at)))) bad.push(`«${eye.said(el) || el.dataset.t}» is ${Math.round(r.width)}×${Math.round(r.height)} px`);
    }
    return bad;
  },
  // The keyboard goes over `home` there and back: what it comes to has a ring, is not under a head that stands over a list, and nothing that scrolls cuts the ring.
  rings(home) {
    const bad = [], all = eye.reached(home);
    for (const el of [...all, ...all.toReversed()]) {
      el.focus({ focusVisible: true });
      const look = getComputedStyle(el), what = eye.said(el) || el.dataset.t, r = eye.box(el);
      if (!el.matches(":focus-visible") || look.outlineStyle === "none") { bad.push(`«${what}» has no ring`); continue; }
      if (!el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2))) bad.push(`the keyboard is on «${what}», which is out of sight`);
      const ring = look.outlineStyle === "auto" ? 3 : parseFloat(look.outlineWidth) + parseFloat(look.outlineOffset);
      let box = el.parentElement;
      while (box !== document.body && getComputedStyle(box).overflow === "visible") box = box.parentElement;
      const room = box === document.body ? { left: 0, top: 0, right: innerWidth, bottom: innerHeight } : eye.box(box);
      const cut = Math.max(room.left - r.left, r.right - room.right, room.top - r.top, r.bottom - room.bottom) + ring;
      if (cut > .5) bad.push(`the ring round «${what}» is cut by ${cut.toFixed(1)} px`);
    }
    return bad;
  },
  // The page's own question, over it.
  question() {
    const bad = [], win = document.querySelector("#confirmOverlay .modal"), r = eye.box(win);
    if (r.left < 0 || r.top < 0 || r.right > innerWidth || r.bottom > innerHeight) bad.push("the question goes out of the screen");
    for (const button of eye.all("button", win).filter((el) => el.checkVisibility())) { const b = eye.box(button); if (!button.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2))) bad.push(`«${eye.said(button)}» is out of sight`); }
    return [...bad, ...eye.place(win, ".modal-actions")];
  },
  // What tells the box of which a part is ticked from the empty one and the full one, by the pictures of the three: how much of each picture is another, and how far the mark of the
  // half one stands out of what it is drawn on. The mark goes over the middle of the box, its ground is above it.
  async looks(empty, half, full) {
    const [none, some, all] = await Promise.all([empty, half, full].map(async (picture) => {
      const drawn = await createImageBitmap(await (await fetch(`data:image/png;base64,${picture}`)).blob()), { width, height } = drawn, pen = new OffscreenCanvas(width, height).getContext("2d");
      pen.drawImage(drawn, 0, 0);
      return { width, height, dots: pen.getImageData(0, 0, width, height).data };
    }));
    const other = (a, b) => { let n = 0; for (let at = 0; at < a.dots.length; at += 4) if ([0, 1, 2].some((c) => Math.abs(a.dots[at + c] - b.dots[at + c]) > 60)) n += 1; return n / (a.dots.length / 4); };
    const light = (x, y) => [...some.dots.slice(4 * (y * some.width + x)).slice(0, 3)].map((c) => c / 255).map((c) => (c <= .03928 ? c / 12.92 : ((c + .055) / 1.055) ** 2.4)).reduce((sum, c, at) => sum + c * [.2126, .7152, .0722][at], 0);
    const x = Math.round(some.width / 2), [a, b] = [light(x, Math.round(some.height / 2)), light(x, Math.round(some.height / 4))].sort((one, two) => two - one), mark = (a + .05) / (b + .05), bad = [];
    if (other(some, none) < .25) bad.push(`it is as an empty one: ${Math.round(other(some, none) * 100)}% of the picture is another`);
    if (other(some, all) < .05) bad.push(`it is as a full one: ${Math.round(other(some, all) * 100)}% of the picture is another`);
    if (mark < 3) bad.push(`its mark is ${mark.toFixed(1)} to 1 to its ground`);
    return bad;
  },
  under: (hook, id) => { const r = eye.box(document.querySelector(`[data-t="${hook}"][data-t-id="${id}"]`)), head = eye.box(document.querySelector(".topbar")); return [r.top >= head.bottom - 1, r.top < innerHeight / 2]; },
  held: () => { const el = document.activeElement; return [el.dataset.t || el.tagName, el.dataset.tId || ""].filter(Boolean).join(":"); },
});
"""


class Visitor(SystemInChrome):
    """The page with a person's hand on it."""

    read, key, tab_on, middle, point, wheel, shoot, type = Person.read, Person.key, Person.tab, Person.middle, Person.press, Person.wheel, Person.shoot, Person.type

    def __init__(self, chrome, server):
        super().__init__(chrome, server)
        for source in (LINES_EYE, WINDOWS_EYE, EYE):
            chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": f"addEventListener('DOMContentLoaded', () => {{ {source} }});"})

    def unfold(self, rows=ROWS):
        """These rows opened, all by one press each, and what they ask for drawn."""
        self.read(f"for (const id of {json.dumps(list(rows))}) document.querySelector(`[data-t=\"system-row-toggle\"][data-t-id=\"${{id}}\"]`).click()")
        self.settle()
        self.settle()

    def tab(self, times=1, shift=False):
        self.tab_on(times, shift)
        return self.read("eye.held()")

    def finger(self, what):
        """A finger put down and taken off, on what it was brought in sight of."""
        self.sight(what)
        x, y = self.middle(what)
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
        self.settle()

    def twice(self, what):
        """A double click on `what`: two presses in one place, the second counted as the second. Answers with the hook of what stands there by then, drawn by the first."""
        x, y = self.middle(what)
        for count in (1, 2):
            under = self.read(f"document.elementFromPoint({x}, {y}).closest('[data-t]')?.dataset.t")
            for kind in ("mousePressed", "mouseReleased"):
                self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "left", "clickCount": count})
            self.settle()
        return under

    def touched(self, on=True):
        """The page under a finger (`pointer: coarse`), or under the mouse again."""
        self.chrome.call("Emulation.setTouchEmulationEnabled", {"enabled": on})

    def picture(self, what):
        """How `what` is drawn, twice as large."""
        x, y, width, height = self.read(f"(() => {{ const r = document.querySelector({json.dumps(what)}).getBoundingClientRect(); return [r.left + scrollX, r.top + scrollY, r.width, r.height]; }})()")
        return self.chrome.call("Page.captureScreenshot", {"clip": {"x": x, "y": y, "width": width, "height": height, "scale": 2}})["data"]

    def sight(self, what):
        self.read(f"document.querySelector({json.dumps(what)}).scrollIntoView({{ block: 'center' }})")


class SystemWalk(Walk):
    """What the walks share: the page, and what is asked of any part of it."""

    WINDOWS = ((1440, 900), (930, 900), (660, 800), (340, 700))
    #: What is held in a hand: a tablet and a phone.
    HELD = WINDOWS[1::2]
    CASES = ("", "long", "many", "trouble", "installing", "empty", "unread", "settings-unread", "viewer")

    def __init__(self, chrome, server, shots):
        super().__init__(chrome, server, shots)
        self.page = Visitor(chrome, server)

    def go(self, part, *of):
        """One part of a walk. A part that could not go on says where it stopped, and the others are walked all the same."""
        try:
            part(*of)
        except RuntimeError as stopped:
            self.problems.append(f"{' '.join((part.__name__, *of))}: stopped: {stopped}")

    def clean(self, what, *questions):
        """Nothing wrong is found by these questions, each a script that answers with a list of what is."""
        for question in questions:
            for problem in list(dict.fromkeys(self.page.read(question)))[:6]:
                self.problems.append(f"{what}: {problem}")

    def fingers(self, what, home, *questions):
        """The same under a finger, on what is held in a hand: each thing is large enough for it, and what grew for it stands in its place."""
        self.page.touched()
        for width, height in self.HELD:
            self.page.window(width, height)
            self.clean(f"{what}, {width} px, for a finger", *questions, f"eye.small({json.dumps(home)})")
        self.page.touched(False)


class Eye(SystemWalk):
    """Every row opened, in every state of the caravan, at the four widths, in the six languages and both themes."""

    SAYS = f"seven rows in {len(SystemWalk.CASES)} states at {len(SystemWalk.WINDOWS)} widths in {len(LANGUAGES)} languages and in both themes"

    def run(self):
        for language in LANGUAGES:
            for case in self.CASES:
                self.go(self.state, language, case)
        return self.problems

    def state(self, language, case):
        page, name = self.page, f"{language}, «{case or 'quiet'}»"
        page.window(*self.WINDOWS[0])
        page.visit(language, case)
        page.unfold()
        for theme in ("dark", "llm"):
            page.read(f"document.documentElement.dataset.theme = '{theme}'")
            self.clean(f"{name}, theme «{theme}»: reads too weakly", "eye.faint('.sys-page')")
        self.clean(f"{name}: is no word", "eye.raw('.sys-page')")
        if language == "ar":
            self.clean(f"{name}: is not read its own way", "eye.ways('.sys-page')")
        for width, height in self.WINDOWS:
            page.window(width, height)
            self.clean(f"{name}, {width} px", "eye.rows()", "eye.poles()")
            self.shoot(page, "rows", language, case or "quiet", width)
            if language == "ru" and case == "long":
                self.clean(f"{name}, {width} px, by the keys", "eye.rings('.sys-page')")
        self.fingers(name, ".sys-page", "eye.rows()")


class Windows(SystemWalk):
    """What a press opens: the choices, the forms, the windows and the questions."""

    SAYS = f"the choices of a right, the forms, the three windows and the page's questions at {len(SystemWalk.WINDOWS)} widths in {len(LANGUAGES)} languages, a box ticked in part"
    #: Each kind of what a right is limited to, by a right limited so.
    CHOICES = ("catalog.read", "params.read", "sets.write", "models.download", "drafts.prepare", "assemblies.stop", "assemblies.startAssigned")
    #: The page's own questions: the row, what is pressed.
    QUESTIONS = (("scouts", "system-scout-token-swap", None), ("driver", "system-driver-install", None), ("people", "system-people-close-others", None), ("people", "system-person-delete", "otto"),
                 ("agents", "system-token-revoke", None))
    #: Of the window «Free up space»: a model of which a part is ticked, one that is not ticked, and one that is.
    BOXES = ("Birch-70B/oakworks", "Cedar-8B/oakworks", "Fern-2B/pinelab")

    def run(self):
        self.go(self.half)
        for language in LANGUAGES:
            for part in (self.choices, self.questions, self.windows):
                self.go(part, language)
        return self.problems

    def half(self):
        """Two models are ticked, and one of them has one more variant by the next reading: its box, and the box of its group, are ticked in part."""
        page, (empty, half, full) = self.page, [self.page.at("system-free-pick", one) for one in self.BOXES]
        page.window(*self.WINDOWS[0])
        page.visit("ru")
        page.press("system-free-space-open")
        page.read(f"for (const box of [{json.dumps(half)}, {json.dumps(full)}]) document.querySelector(box).click()")
        self.controller.then("grown")
        page.read("document.dispatchEvent(new Event('visibilitychange'))")
        page.wait(f"document.querySelector({json.dumps(half)}).indeterminate")
        for width, height in self.WINDOWS:
            page.window(width, height)
            for theme in ("dark", "llm"):
                page.read(f"document.documentElement.dataset.theme = '{theme}'")
                page.settle()
                self.shoot(page, "half", theme, width)
                for box in (half, page.at("system-free-pick-all", "free")):
                    drawn = [page.picture(one) for one in (empty, box, full)]
                    self.clean(f"a box ticked in part ({box}), {width} px, theme «{theme}»", f"eye.looks(...{json.dumps(drawn)})")
        page.read("document.documentElement.dataset.theme = 'dark'")

    def widths(self, name, home, *questions):
        for width, height in self.WINDOWS:
            self.page.window(width, height)
            self.page.settle()
            self.clean(f"{name}, {width} px", *questions)
            self.shoot(self.page, *name.replace("«", "").replace("»", "").replace(":", "").split(", "), width)
        for theme in ("dark", "llm"):
            self.page.read(f"document.documentElement.dataset.theme = '{theme}'")
            self.clean(f"{name}, theme «{theme}»: reads too weakly", f"eye.faint({json.dumps(home)})")
        self.clean(f"{name}: is no word", f"eye.raw({json.dumps(home)})")
        self.fingers(name, home, *questions)
        self.page.read("document.documentElement.dataset.theme = 'dark'")
        self.page.window(*self.WINDOWS[0])

    def choices(self, language):
        """Every choice of a right over long names, with the forms of a person and of an agent open beside it."""
        page = self.page
        page.visit(language, "long")
        page.unfold(("people", "agents"))
        page.press("system-person-add")
        page.press("system-agent-add")
        for right in self.CHOICES:
            if page.read(f"!!document.querySelector({json.dumps(page.at('system-right-edit', right))})"):
                page.press("system-right-edit", right)
            else:
                page.press("system-right-turn", right)
            if page.read("!!document.querySelector('[data-t=\"system-right-more\"]')"):
                page.press("system-right-more")
            self.widths(f"{language}, the choice of «{right}»", ".sys-page", "eye.rows()", "eye.poles()", "eye.fields()")

    def questions(self, language):
        page = self.page
        page.visit(language)
        page.unfold()
        for row, hook, name in self.QUESTIONS:
            page.press(hook, name)
            page.wait("!document.getElementById('confirmOverlay').hidden")
            self.widths(f"{language}, the question of «{hook}» in {row}", "#confirmOverlay .modal", "eye.question()")
            page.key("Escape", 27)
            page.wait("document.getElementById('confirmOverlay').hidden")

    def windows(self, language):
        page = self.page
        page.visit(language, "long")
        page.unfold(("disk", "people", "agents"))
        frame = "eye.frame()", "eye.place(document.querySelector('dialog'), eye.HOLDS)", "eye.rings('dialog')"
        page.press("system-free-space-open")
        page.wait("document.querySelector('dialog')")
        self.widths(f"{language}, the window «Free up space»", "dialog", *frame)
        page.read("for (const one of document.querySelectorAll('[data-t=\"system-free-pick\"]')) one.click()")
        page.read("document.querySelector('[data-t=\"system-free-group\"][data-t-id=\"needed\"] button, [data-t=\"system-free-needed\"]')?.click()")
        page.settle()
        self.widths(f"{language}, the window with everything opened and ticked", "dialog", *frame)
        page.press("system-free-delete")
        self.widths(f"{language}, the question of the window", "dialog", *frame)
        page.key("Escape", 27)
        page.read("document.querySelector('dialog') && document.querySelector('[data-t=\"system-free-space-close\"]').click()")
        page.wait("!document.querySelector('dialog')")
        for name, hook, of in (("a password", "system-person-password", "mira"), ("a token", "system-token-issue", None)):
            page.press(hook, of)
            page.wait("document.querySelector('dialog')")
            if of is None:
                page.press("system-token-term", "own")
            self.widths(f"{language}, the window of {name}", "dialog", *frame)
            page.key("Escape", 27)
            page.wait("!document.querySelector('dialog')")


class Hand(SystemWalk):
    """One person's way over the page."""

    SAYS = "the mouse, the keys and a finger over the rows, a switch, a field, a window and a question"

    def run(self):
        for step in (self.mouse, self.keys, self.typing, self.window, self.question, self.address, self.double, self.touch):
            self.go(step)
        return self.problems

    def opened(self):
        return self.page.read("eye.all('.sys-row.is-open').map((el) => el.dataset.tId)")

    def mouse(self):
        page = self.page
        page.window(1440, 900)
        page.visit("ru")
        page.point(page.at("system-row-state", "scouts"))
        page.settle()
        self.expect("a press on the line opens the row", self.opened(), ["scouts"])
        page.point(page.at("system-row-toggle", "scouts"))
        page.settle()
        self.expect("a press on its name shuts it", self.opened(), [])
        page.point(page.at("system-free-space-open"))
        page.settle()
        self.expect("a press on the button of a line does the button's work and opens no row", [page.read("!!document.querySelector('dialog')"), self.opened()], [True, []])
        page.key("Escape", 27)
        page.wait("!document.querySelector('dialog')")
        x, y = page.read("(() => { const r = eye.box(document.querySelector('[data-t=\"system-row-state\"][data-t-id=\"caravan\"] span')); return [r.left + 4, r.top + r.height / 2]; })()")
        for kind, at in (("mousePressed", x), ("mouseMoved", x + 120), ("mouseReleased", x + 120)):
            page.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": at, "y": y, "button": "left", "buttons": 1, "clickCount": 1})
        page.settle()
        self.expect("words marked with the mouse stay marked, and the row stays shut", [page.read("String(getSelection()).length > 3"), self.opened()], [True, []])
        # A button that goes with its press takes the keyboard with it, and the page would jump to where the keyboard is put.
        page.visit("ru", "long")
        page.unfold(("agents",))
        edit = page.at("system-right-edit", "assemblies.stop")
        page.sight(edit)
        stood = page.read("scrollY")
        for what, hook in (("a choice opens under the hand", edit), ("a choice put away leaves the page there too", page.at("system-right-shut"))):
            page.point(hook)
            page.settle()
            self.expect(f"{what}: the page stays where it was", [page.read("scrollY") - stood, page.read("eye.held()")], [0, "system-right-turn:assemblies.stop"])

    def keys(self):
        page = self.page
        page.visit("ru")
        page.read(f"document.querySelector({json.dumps(page.at('system-row-toggle', 'caravan'))}).focus()")
        self.expect("Tab goes from name to name, by the button of a line where it has one", [page.tab() for _ in range(3)], ["system-row-toggle:scouts", "system-row-toggle:disk", "system-free-space-open"])
        page.tab(2, shift=True)
        page.key("Enter", 13)
        page.settle()
        self.expect("Enter opens the row, and the keyboard is on its name", [self.opened(), page.read("eye.held()")], [["scouts"], "system-row-toggle:scouts"])
        self.expect("the next Tab is on what is under it", page.tab(), "system-scout-token-show")
        page.key("Enter", 13)
        page.wait("document.querySelector('[data-t=\"system-scout-token\"]')")
        page.settle()
        self.expect("the row is drawn anew, the keyboard is where it was", page.read("eye.held()"), "system-scout-token-show")
        page.visit("ru")
        page.unfold(("agents",))
        turn = page.at("system-right-turn", "engine_ids.review")
        page.read(f"document.querySelector({json.dumps(turn)}).focus()")
        page.key(" ", 32)
        page.wait(f"document.querySelector({json.dumps(turn)}).getAttribute('aria-checked') === 'true'")
        page.settle()
        self.expect("Space turns a switch, the keyboard stays on it", page.read("eye.held()"), "system-right-turn:engine_ids.review")
        self.expect("one change was sent, and the other rights went with it", [[door, len(body["grants"])] for door, body in self.controller.asked], [["auth/agents", 9]])
        page.read(f"document.querySelector({json.dumps(page.at('system-right-edit', 'models.download'))}).focus()")
        page.key("Enter", 13)
        page.settle()
        self.expect("Enter opens a choice, and the next Tab is in it", [page.read("eye.held()"), page.tab()], ["system-right-turn:models.download", "system-right-chip:local"])
        page.tab(2)
        page.key("Enter", 13)
        page.settle()
        self.expect("the choice is put away, and the keyboard is on its right", [page.read("eye.held()"), page.read("!!document.querySelector('[data-t=\"system-right-picker\"]')")], ["system-right-turn:models.download", False])

    def typing(self):
        page = self.page
        page.visit("ru")
        page.unfold(("people",))
        page.press("system-person-add")
        page.type("vera")
        page.read("document.dispatchEvent(new Event('visibilitychange'))")
        page.settle()
        page.settle()
        self.expect("what is typed and the caret outlive the page's reading", page.read("[document.activeElement.value, document.activeElement.selectionStart, eye.held()]"), ["vera", 4, "system-person-new-name"])

    def window(self):
        page = self.page
        page.visit("ru")
        page.read("document.querySelector('[data-t=\"system-free-space-open\"]').focus()")
        page.key("Enter", 13)
        page.wait("document.querySelector('dialog')")
        self.expect("the keyboard is in the window", page.read("!!document.activeElement.closest('dialog')"), True)
        page.key("Escape", 27)
        page.wait("!document.querySelector('dialog')")
        self.expect("Esc shuts the window, and the keyboard is on the button that opened it", page.read("eye.held()"), "system-free-space-open")

    def question(self):
        page = self.page
        page.visit("ru")
        page.unfold(("scouts",))
        page.read("document.querySelector('[data-t=\"system-scout-token-swap\"]').focus()")
        page.key("Enter", 13)
        # The question takes the keyboard a frame after it is shown: a key pressed before that is still the button's.
        asked = "!document.getElementById('confirmOverlay').hidden && document.activeElement.closest('#confirmOverlay')"
        page.wait(asked)
        page.key("Escape", 27)
        page.wait("document.getElementById('confirmOverlay').hidden")
        self.expect("Esc is a no: nothing was sent", self.controller.asked, [])
        self.expect("the keyboard is on the button that asked", page.read("eye.held()"), "system-scout-token-swap")
        page.unfold(("people",))
        page.read("document.querySelector('[data-t=\"system-person-delete\"]').focus()")
        page.key("Enter", 13)
        page.wait(asked)
        page.tab()
        page.key("Enter", 13)
        page.wait("document.getElementById('confirmOverlay').hidden && !document.querySelector('[data-t=\"system-person-delete\"]')")
        page.settle()
        self.expect("a yes took the button away with its person: the keyboard is beside it", page.read("eye.held()"), "system-person-add")

    def address(self):
        page = self.page
        # The head of the page is one line, two, three, and goes up with the page.
        for width, height in ((1440, 600), (930, 600), (740, 600), (340, 600)):
            page.window(width, height)
            for word, row in (("security", "people"), ("agents", "agents")):
                page.visit("ru", "long", hash_=word)
                self.expect(f"{width} px, #{word}: the row is open, below the head of the page and in sight", [self.opened(), page.read(f"eye.under('system-row', '{row}')")], [[row], [True, True]])

    def double(self):
        """A double click where one press is meant. In a low window — a phone on its side, a page twice as large — the question of «Free up space» is as high as the list it takes the
        place of, and its own button stands where «Delete…» was pressed: the second press is no answer to what nobody has read."""
        page = self.page
        page.window(844, 390)
        page.visit("ru", "heap")
        page.press("system-free-space-open")
        page.press("system-free-pick-all", "free")
        self.expect("a double click on «Delete…» falls on the button of its question, and deletes nothing", [page.twice(page.at("system-free-delete")), self.controller.asked], ["system-free-do", []])
        page.point(page.at("system-free-do"))
        page.settle()
        self.expect("a press after the question was read deletes", [door for door, _ in self.controller.asked], ["models/gc"])

    def touch(self):
        page = self.page
        page.window(340, 700)
        page.touched()
        page.visit("ru")
        page.finger(page.at("system-row-state", "agents"))
        self.expect("a finger on the line opens the row", self.opened(), ["agents"])
        turn = page.at("system-right-turn", "model_fits.write")
        page.finger(turn)
        page.wait(f"document.querySelector({json.dumps(turn)}).getAttribute('aria-checked') === 'true'")
        self.expect("a finger turns a switch, once", len(self.controller.asked), 1)
        page.touched(False)


if __name__ == "__main__":
    sys.exit(main("system page in Chrome", {"eye": Eye, "windows": Windows, "hand": Hand}, SystemServer))
