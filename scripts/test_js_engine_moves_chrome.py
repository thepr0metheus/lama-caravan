#!/usr/bin/env python3
"""The strip over the engine IDs of /engines and its two windows in a real Chrome, seen and pressed (issue #760; the owner's choice of 2026-12-23, «Полоса над таблицей»).

What each line and each window says is held in node (test_js_engine_moves.py, test_js_engine_move_windows.py). Here is what an eye and a hand meet, on the page
itself over the made-up caravan of those tests (_js_engine_moves.mjs), one name in it as long as a person gives.

`--only eye`: windows 340, 640, 930 and 1440 px wide, in six languages, with a line of every kind at once:
  * a line stands inside its block, its words, its buttons and its ✕ inside the line, and nothing of them on another;
  * a window stands inside the screen with its head and its buttons in sight, however long its list is, and a row's words stay in the row;
  * each sentence is read the way its language is; in both themes words stand out from their ground by 4.5 to 1;
  * the strip comes with the table: the table stands where it was drawn first, also where the caravan answers the strip a second later than the table.
`--only hand`: one person's way, by the keys and by the mouse:
  * Tab comes to the buttons of a line in their order, Enter opens the window, Space ticks, Esc gives the keyboard back to the button that opened it;
  * the main button of a window leaves the keyboard on the line, and the next Tab is on that line's first button;
  * the list of 44 builds scrolls by itself, the row that ticks all and the window's buttons stay where they are;
  * Esc in the search clears it first, Enter in it writes nothing; a press on the ✕ of a line puts it away and moves the table by that line only.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_engine_moves_chrome.py [--only eye|hand] [--shots DIR]
"""
import argparse
import base64
import json
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from _page_in_chrome import LANGUAGES, PageController, PageInChrome  # noqa: E402
from test_js_build_focus import Chrome  # noqa: E402

#: The made-up caravan answers inside the page: `fetch` asks it instead of a controller, and `__caravan` is there to be changed by the test. `__stood` — where
#: the table stood under the head of its block at every painting, `__reading` — what the strip's place said while its answer was on the way. The browser remembers
#: `__late`: how many ms later than the rest the strip is answered on the next opening.
WORLD = """(() => {
  %s
  const caravan = window.__caravan = new MadeUpCaravan();
  const go = (engine, version, number, names = null) => caravan.move({ engine, to: { number, rowId: `r-${number}`, version }, newest: version,
    builds: caravan.engines[engine].builds.filter((build) => build.on !== number && (!names || names.includes(build.name))) });
  %s
  window.fetch = async (path, { method = "GET", body } = {}) => {
    const answer = (said, status) => new Response(JSON.stringify(said), { status, headers: { "content-type": "application/json" } });
    if (method === "GET" && path.endsWith("/engine-moves")) await new Promise((done) => setTimeout(done, Number(localStorage.getItem("__late"))));
    try { return answer(await caravan.call(new URL(path, location.href).pathname, { method, body: body && JSON.parse(body) }), 200); }
    catch (error) { return answer(error.data || { ok: false, error: error.message }, error.status || 404); }
  };
  window.__stood = [];
  const look = () => {
    const table = document.querySelector(".engine-ids-table"), top = table && Math.round(table.getBoundingClientRect().top - document.getElementById("engine-ids").getBoundingClientRect().top);
    if (table && __stood.at(-1) !== top) __stood.push(top);
    window.__reading ||= document.querySelector('[data-t="engine-moves-reading"]')?.innerText;
    requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
})();"""

LONG = "gale-07-a-name-as-long-as-people-give-them_with_no_place_to_break_it_anywhere_Q4_K_M"
#: A line of every kind: a move two builds of which did not start, one of a part of the builds, builds on an old version — one of them its group would put on no card —,
#: commands that wait, a version that goes, one its machine did not let go and says why, and an engine put away. In the windows behind them: a start line that takes
#: no setting of a build, and a folder named in a field that the build's form does not have.
EVERY_KIND = """
  go("basalt", "0.10.0", "E21"); caravan.start("basalt", { only: ["north-7b"] });
  for (const at of [1, 2]) Object.assign(caravan.engines.basalt.last.builds[at], { state: "failed", why: { error: "exit 1" } });
  const readMoves = caravan.movesOf.bind(caravan), preview = caravan.preview.bind(caravan);
  caravan.movesOf = (engine, one) => {
    const state = readMoves(engine, one);
    if (engine === "basalt") state.restarts = [
      { ...state.last.builds[0], to: state.last.to, phase: "draining" },
      { ...state.last.builds[1], to: state.last.to, phase: "failed", why: { error: "exit 1" } },
      { ...state.last.builds[2], to: state.last.to, phase: "stayed", why: { error: "missing file", key: "engineRestartFile", params: { file: "a.gguf" } } }
    ];
    return state;
  };
  caravan.preview = (args) => {
    const plan = preview(args);
    for (const build of plan.builds) Object.assign(build, { running: true, healthSeconds: 17 });
    return plan;
  };
  go("ik-llama-cpp", "2026-12-23-5d6e7f8", "E35", ["quartz-20b"]); caravan.start("ik-llama-cpp");
  caravan.bareLines = ["E35"]; caravan.lost["quartz-9b"] = ["KV cache type", "Context size", "Parallel requests"].map((name) => ({ alias: name, name, value: "17", known: true }));
  caravan.engines.basalt.versions.push(version("0.5.0", [["E42"]], 290352540, { named: [{ number: null, builds: [{ cellId: "c-opal", name: "%s", engine: "llama-server" }],
    places: [{ kind: "field", name: "CHAT_TEMPLATE_FILE", kept: false }] }] }));
  caravan.arrives("llama-server", "v1.1.2", ["E37", 78], 671088640); caravan.build("llama-server", "gale-07").name = "%s"; caravan.grouped = ["gale-01"]; caravan.nowhere = ["gale-02"];
  for (const name of ["%s", "gale-31"]) caravan.lost[name] = [{ alias: "cache-type", name: "KV cache type", value: "q8_0", known: false }];
  caravan.engines.prism.versions[0].bytes = 290352540; caravan.remove({ engine: "prism", versions: [{ version: "prism-b10743-adfffbe" }] });
  caravan.remove({ engine: "strata", versions: [{ version: "v0.2.28" }, { version: "v0.2.24" }] }); caravan.removed("strata");
  caravan.removed("strata", { error: "alpha-pc: running", key: "engineMachineRefused", params: { host: "alpha-pc", why: "Strata v0.2.24 is running from this folder: stop its cells first (mesa-120b, pid 40404)" } });
  caravan.arrives("unsloth", "b13600-mix-1a2b3c4", ["E40", 72, { offers: 3 }], 472315660);
  caravan.engines.transcribe.versions[1].ids = [{ number: "E41", rowId: "r-E41", commands: 0, name: null, offers: 0, refusal: null }]; caravan.engines.transcribe.hidden = "v0.5.2";
""" % (LONG, LONG, LONG)

#: What the test reads off the page. `strip`, `win` — what stands out of its place, in words; `faint` — words that read too weakly on their ground; `turned` —
#: sentences read against their language: with an Arabic letter in it one is read from the right, and so is a day, which the language itself marks so (U+200F).
EYE = r"""
window.eye = {
  all: (what, from = document) => [...from.querySelectorAll(what)],
  box: (el) => el.getBoundingClientRect(),
  said: (el) => (el.getAttribute("aria-label") || el.innerText || "").replace(/\s+/g, " ").trim().slice(0, 60),
  out(home, el, bad, what = eye.said(el)) {
    const a = eye.box(home), b = eye.box(el);
    if (b.left < a.left - 1 || b.right > a.right + 1 || b.top < a.top - 1 || b.bottom > a.bottom + 1) bad.push(`«${what}» goes out of ${home.className || home.tagName}`);
    if (el.scrollWidth > el.clientWidth + 1 && el.clientWidth) bad.push(`the words of «${what}» go out of it`);
  },
  apart(parts, bad) {
    parts.forEach((one, at) => parts.slice(at + 1).forEach((other) => { const a = eye.box(one), b = eye.box(other);
      if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1) bad.push(`«${eye.said(one)}» stands on «${eye.said(other)}»`); }));
  },
  strip() {
    const bad = [], body = document.querySelector(".engine-ids-body");
    for (const line of eye.all(".engine-moves-line")) {
      const words = line.querySelector(".engine-moves-words"), parts = [words, ...eye.all("button", line)];
      eye.out(body, line, bad); parts.forEach((part) => eye.out(line, part, bad)); eye.apart(parts, bad);
      if (eye.box(words).width < Math.min(260, eye.box(words.parentElement).width) - 1) bad.push(`the words of «${eye.said(words)}» are squeezed by its buttons`);
    }
    const hidden = document.querySelector('[data-t="engine-moves-hidden"]'); if (hidden) eye.out(document.querySelector(".engine-ids-head"), hidden, bad);
    return bad;
  },
  win() {
    const bad = [], win = document.querySelector("dialog"), list = win.querySelector(".engine-ticks-list"), r = eye.box(win);
    if (r.left < 0 || r.top < 0 || r.right > innerWidth || r.bottom > innerHeight) bad.push("the window goes out of the screen");
    const [title, shut] = ["h2", "header button"].map((what) => eye.box(win.querySelector(what))); if (shut.top > title.top + 8 || shut.left < title.right) bad.push("the ✕ does not stand beside the title");
    for (const part of eye.all("h2, header button, footer button, .engine-ticks-list, .engine-ticks-notes p, .engine-move-to > *, .engine-ticks-find", win)) eye.out(win, part, bad);
    const [head, body, foot] = ["header", "[data-win-body]", "footer"].map((what) => win.querySelector(what)); eye.apart([head, body, foot], bad); eye.apart(eye.all("button", foot), bad);
    if (body.scrollHeight > body.clientHeight + 1 && innerHeight > 600) bad.push("the window scrolls and not its list alone");
    const all = list.querySelector(".is-all"), room = parseFloat(getComputedStyle(list.firstElementChild).scrollPaddingTop) || 0;
    if (all && eye.box(all).height > room) bad.push(`the row that ticks all is ${Math.round(eye.box(all).height)} px high and hides a box the keyboard comes back to: ${room} px are kept for it`);
    for (const row of eye.all(".engine-ticks-row", list)) { const parts = [...row.firstElementChild.children]; parts.forEach((part) => eye.out(row, part, bad)); eye.apart(parts, bad); }
    for (const button of eye.all('[data-t="engine-restart"]', list)) eye.out(button.parentElement, button, bad);
    return bad;
  },
  paint: Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true }),
  // A colour as the browser paints it over `ground`: [red, green, blue].
  over(colour, ground) { eye.paint.fillStyle = `rgb(${ground})`; eye.paint.fillRect(0, 0, 1, 1); eye.paint.fillStyle = colour; eye.paint.fillRect(0, 0, 1, 1); return [...eye.paint.getImageData(0, 0, 1, 1).data].slice(0, 3); },
  contrast(el) {
    const up = []; for (let one = el; one; one = one.parentElement) up.unshift(one);
    let ground = [0, 0, 0], ink = null;
    for (const one of up) { const look = getComputedStyle(one); ground = eye.over(look.backgroundColor, ground); if (Number(look.opacity) < 1) return 21; if (one === el) ink = eye.over(look.color, ground); }
    const light = (rgb) => rgb.map((c) => c / 255).map((c) => (c <= .03928 ? c / 12.92 : ((c + .055) / 1.055) ** 2.4)).reduce((sum, c, at) => sum + c * [.2126, .7152, .0722][at], 0);
    const [a, b] = [light(ink), light(ground)].sort((x, y) => y - x); return (a + .05) / (b + .05);
  },
  faint(home) {
    return eye.all(`${home} :is(p, bdi, button, h2, h3, h4, label, legend, small, code, pre, mark, b, a, span, select)`).filter((el) => [...el.childNodes].some((one) => one.nodeType === 3 && one.data.trim()) && el.checkVisibility())
      .map((el) => [eye.said(el), eye.contrast(el)]).filter(([, got]) => got < 4.5).map(([what, got]) => `«${what}» ${got.toFixed(1)}`);
  },
  // Whether a reason in the open window says the sentence `key` of the dictionary, whatever stands in the places of its names.
  async says(key) {
    const { t } = await import("/js/i18n.js"), pieces = t(key).split(/\{\w+\}/).map((piece) => piece.trim()).filter(Boolean);
    return eye.all(".engine-ticks-why", document.querySelector("dialog")).some((one) => pieces.every((piece) => one.innerText.includes(piece)));
  },
  turned: (home) => eye.all(`${home} :is(p, h2, bdi, .ui-btn, .engine-ticks-side, .engine-ticks-why, .engine-move-stands)`).filter((el) => /[\u0600-\u06ff\u200f]/.test(el.innerText) !== (getComputedStyle(el).direction === "rtl")).map(eye.said),
  // What the page wrote last is painted, and `__stood` has it.
  drawn: () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
  at() { const el = document.activeElement, data = el.dataset; return data.engineTicks || data.enginesFocus || (el.hasAttribute("data-win-close") ? "close" : data.t || el.tagName); },
};
"""


class Person(PageInChrome):
    """The page with a person's hand on it. `world` — what the caravan came to before the page was opened."""

    LINE = '[data-t="engine-moves-line"]'

    def __init__(self, chrome, controller, world, lines):
        super().__init__(chrome, controller, f"document.querySelectorAll('{self.LINE}').length === {lines} && document.body.dataset.tState !== 'loading'")
        caravan = (HERE / "_js_engine_moves.mjs").read_text(encoding="utf-8").replace("export ", "")
        self.scripts = [chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": source})["identifier"] for source in (WORLD % (caravan, world), EYE)]

    def leave(self):
        for script in self.scripts:
            self.chrome.call("Page.removeScriptToEvaluateOnNewDocument", {"identifier": script})

    def read(self, script):
        return self.chrome.eval(script)

    def key(self, key, code, shift=False):
        """A key pressed and let go; Enter and Space come with their character, as from a real keyboard: a button is pressed by that."""
        text = {"text": {"Enter": "\r", " ": " "}[key]} if key in ("Enter", " ") else {}
        for kind in ("keyDown", "keyUp"):
            self.chrome.call("Input.dispatchKeyEvent", {"type": kind, "key": key, "code": "Space" if key == " " else key, "windowsVirtualKeyCode": code, "modifiers": 8 if shift else 0, **(text if kind == "keyDown" else {})})

    def tab(self, times=1, shift=False):
        for _ in range(times):
            self.key("Tab", 9, shift)
        return self.read("eye.at()")

    def type(self, words):
        for letter in words:
            self.chrome.call("Input.insertText", {"text": letter})

    def middle(self, what):
        return self.read(f"(() => {{ const r = document.querySelector({json.dumps(what)}).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }})()")

    def press(self, what):
        x, y = self.middle(what)
        for kind in ("mousePressed", "mouseReleased"):
            self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "left", "clickCount": 1})

    def wheel(self, what, by):
        x, y = self.middle(what)
        self.chrome.call("Input.dispatchMouseEvent", {"type": "mouseWheel", "x": x, "y": y, "deltaX": 0, "deltaY": by})

    def act(self, engine, act):
        self.press(f'[data-t="engine-moves-act"][data-t-id="{engine}:{act}"]')

    def deed(self, words):
        self.wait(f"document.querySelector('[data-t=\"engine-ticks-do\"]')?.innerText === {json.dumps(words)}")

    def shoot(self, file):
        file.write_bytes(base64.b64decode(self.chrome.call("Page.captureScreenshot")["data"]))


class Walk:
    """What the two walks share: the pages they open, the words of what is wrong, the pictures."""

    #: What it has looked at, said when nothing is wrong.
    SAYS = ""

    def __init__(self, chrome, controller, shots):
        self.chrome, self.controller, self.shots = chrome, controller, shots
        self.problems = []

    def person(self, world, lines):
        return Person(self.chrome, self.controller, world, lines)

    def expect(self, what, got, want):
        if got != want:
            self.problems.append(f"{what}: {got!r}, expected {want!r}")

    def shoot(self, person, *names):
        if self.shots:
            person.shoot(self.shots / ("-".join(map(str, names)) + ".png"))


class Eye(Walk):
    """Every line and both windows at the four widths, in the six languages; the look of each in both themes."""

    WINDOWS = ((1440, 900), (930, 900), (640, 800), (340, 700))
    SAYS = f"the strip and its two windows at {len(WINDOWS)} widths in {len(LANGUAGES)} languages and in both themes"
    #: Both windows, each as often as it has another thing to say: the engine whose line opens it, and the button there.
    OPEN = {"move": ("llama-server", "open"), "line": ("ik-llama-cpp", "rest"), "remove": ("strata", "remove"), "restart": ("basalt", "remove")}
    #: The reason a window has to say, by its key in the dictionary: a start line that takes no settings, a field the build's form does not have.
    REASONS = {"line": "engineMoveWinNoSettings", "restart": "engineNamedFieldUnshown"}

    def run(self):
        person = self.person(EVERY_KIND, 6)
        for language in LANGUAGES:
            person.window(*self.WINDOWS[0])
            person.open(language)
            self.expect(f"{language}: the table stands where it was drawn first", person.read("eye.drawn().then(() => __stood.length)"), 1)
            for theme in ("dark", "llm"):
                person.read(f"document.documentElement.dataset.theme = {json.dumps(theme)}")
                self.expect(f"{language}, theme «{theme}», the strip: what reads too weakly", person.read("eye.faint('.engine-moves')"), [])
                for name, (engine, act) in self.OPEN.items():
                    person.act(engine, act)
                    person.wait("document.querySelectorAll('.engine-ticks-notes p').length")
                    self.expect(f"{language}, theme «{theme}», the window «{name}»: what reads too weakly", person.read("eye.faint('dialog')"), [])
                    person.key("Escape", 27)
            for width, height in self.WINDOWS:
                self.look(person, language, width, height)
        self.late(person)
        person.leave()
        return self.problems

    def late(self, person):
        """The strip is answered a second later than the table: its place is as high as it was the last time, the table under it stands."""
        for width, height in (self.WINDOWS[0], self.WINDOWS[-1]):
            person.window(width, height)
            person.read("localStorage.removeItem('__late')")
            person.open("ru")
            person.read("localStorage.setItem('__late', '1000')")
            person.open("ru")
            self.expect(f"{width} px, a late strip: what its place said, the table stands where it was drawn first", person.read("eye.drawn().then(() => [window.__reading, __stood.length])"), ["Читаю, на каких версиях стоят сборки…", 1])
        person.read("localStorage.removeItem('__late')")

    def look(self, person, language, width, height):
        person.window(width, height)
        where = f"{language}, {width} px"
        self.expect(f"{where}, the strip", person.read("eye.strip()"), [])
        self.expect(f"{where}, the strip: sentences read against their language", person.read("eye.turned('.engine-moves')"), [])
        self.expect(f"{where}, separate returns and both refusals", person.read("""(() => {
            const line=document.querySelector('[data-engine-moves-line="basalt"]'), words=line.querySelector(".engine-moves-words");
            return [!!line.querySelector('[data-engine-moves-act="undoRestart"]'), !!line.querySelector('[data-engine-moves-act="undoFailed"]'),
              words.title.includes("exit 1"), words.title.includes("a.gguf"), words.innerText.includes("c331a"), words.innerText.includes("c332a")];
        })()"""), [True] * 6)
        self.shoot(person, "strip", language, width)
        for name, (engine, act) in self.OPEN.items():
            person.read(f"document.querySelector('[data-t-id=\"{engine}:{act}\"]').scrollIntoView({{ block: 'center' }})")
            person.act(engine, act)
            person.wait("document.querySelectorAll('.engine-ticks-notes p').length")
            if name == "restart":
                self.expect(f"{where}, one restart button per old process", person.read("eye.all('[data-t=engine-restart]').length"), 2)
            if name in self.REASONS:
                self.expect(f"{where}, the window «{name}»: its reason is said in the words of the language", person.read(f"eye.says({json.dumps(self.REASONS[name])})"), True)
            self.expect(f"{where}, the window «{name}»", person.read("eye.win()"), [])
            self.expect(f"{where}, the window «{name}»: sentences read against their language", person.read("eye.turned('dialog')"), [])
            self.shoot(person, name, language, width)
            person.key("Escape", 27)
            person.wait("!document.querySelector('dialog')")


class Hand(Walk):
    """One person's way through the strip, by the keys and by the mouse."""

    SAYS = "the keys and the mouse on the lines and in both windows, a list of 44 builds, a line put away"

    def run(self):
        self.keys()
        self.long_list()
        self.away()
        return self.problems

    def keys(self):
        person = self.person("", 3)
        person.window(1440, 900)
        person.open("ru")
        person.read("document.querySelector('[data-t=\"engine-ids-new\"]').focus()")
        self.expect("Tab goes along the line", [person.tab() for _ in range(4)], ["engine-moves-open:basalt", "engine-moves-remove:basalt", "engine-moves-hide:basalt", "engine-moves-open:ik-llama-cpp"])
        self.expect("Shift and Tab go back", person.tab(3, shift=True), "engine-moves-open:basalt")
        person.key("Enter", 13)
        person.deed("Перевести 3 сборки")
        self.expect("Enter opens the window, the keyboard is in it", person.read("eye.at()"), "close")
        self.expect("Tab goes down the window", [person.tab() for _ in range(7)], ["to", "all", "c330a", "c331a", "c332a", "cancel", "do"])
        person.tab(4, shift=True)
        person.key(" ", 32)
        person.deed("Перевести 2 сборки")
        self.expect("Space ticks, the keyboard stays on the box", person.read("[eye.at(), document.activeElement.checked]"), ["c330a", False])
        person.key("Escape", 27)
        self.expect("Esc shuts the window, the keyboard is on the button that opened it", person.read("[!!document.querySelector('dialog'), eye.at()]"), [False, "engine-moves-open:basalt"])
        person.key("Enter", 13)
        person.deed("Перевести 3 сборки")
        stood = person.read("__stood.length")
        person.tab(7)
        person.key("Enter", 13)
        person.wait("!document.querySelector('dialog')")
        self.expect("after the write the keyboard is on the line", person.read("eye.at()"), "engine-moves-line:basalt")
        self.expect("the table stands where it stood", person.read("__stood.length"), stood)
        self.expect("the next Tab is on the line's first button", person.tab(), "engine-moves-back:basalt")
        self.shoot(person, "moved")
        person.key("Enter", 13)
        person.wait("document.querySelector('[data-t-id=\"basalt:open\"]')")
        self.expect("put back by the keyboard", person.read("[eye.at(), __caravan.calls.filter(([method]) => method === 'POST').map(([, path]) => path.split('/').at(-1))]"),
                    ["engine-moves-line:basalt", ["preview", "preview", "move", "back"]])
        person.leave()

    def long_list(self):
        person = self.person(EVERY_KIND, 6)
        person.window(930, 640)
        person.open("ru")
        person.read("document.querySelector('[data-t-id=\"llama-server:open\"]').scrollIntoView({ block: 'center' })")
        person.act("llama-server", "open")
        person.deed("Перевести 41 сборку")
        stands = "['.is-all', 'footer'].map((what) => Math.round(document.querySelector(`dialog ${what}`).getBoundingClientRect().top))"
        # The rows before the sticky selector also show each measured loading time.
        person.wheel(".engine-ticks-scroll", 480)
        person.wait("document.querySelector('.engine-ticks-scroll').scrollTop > 440")
        first = person.read(stands)
        person.wheel(".engine-ticks-scroll", 5000)
        person.wait("(() => { const list = document.querySelector('.engine-ticks-scroll'); return list.scrollTop + list.clientHeight >= list.scrollHeight - 2; })()")
        self.expect("the list scrolls to its end by itself: the row that ticks all and the buttons stand", person.read(stands), first)
        self.expect("the last build is in sight", person.read("(() => { const row = [...document.querySelectorAll('li.engine-ticks-row')].at(-1); return [row.innerText.split('\\n')[0], row.getBoundingClientRect().bottom <= "
                                                              "document.querySelector('.engine-ticks-list').getBoundingClientRect().bottom]; })()"), ["gale-44", True])
        person.read("[...document.querySelectorAll('.engine-ticks-row input')].at(-1).focus()")
        seen = "(() => { const el = document.activeElement, r = el.getBoundingClientRect(); return document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2) === el; })()"
        self.expect("Shift and Tab go back up the list: no box the keyboard is on stands under another row", [at for at in (person.tab(shift=True) for _ in range(40)) if not person.read(seen)], [])
        person.press(".engine-ticks-find")
        person.type("gale-3")
        rows = "[...document.querySelectorAll('li.engine-ticks-row')].filter((row) => row.checkVisibility()).length"
        self.expect("the search leaves those it finds", person.read(rows), 10)
        person.key("Enter", 13)
        self.expect("Enter in the search writes nothing", person.read("[!!document.querySelector('dialog'), eye.at(), __caravan.calls.some(([, path]) => path.endsWith('/move'))]"), [True, "find", False])
        person.press('dialog [data-engine-ticks="c0329a"]')
        person.deed("Перевести 40 сборок")
        self.expect("a press on a row found ticks it off, the search stands", person.read(f"[{rows}, document.querySelector('.engine-ticks-find').value]"), [10, "gale-3"])
        person.press(".engine-ticks-find")
        person.key("Escape", 27)
        self.expect("Esc in the search clears it first", person.read(f"[!!document.querySelector('dialog'), document.querySelector('.engine-ticks-find').value, {rows}]"), [True, "", 44])
        person.window(640, 380)
        self.expect("a low window: two builds of the list are in sight, and the buttons", person.read("(() => { const list = document.querySelector('.engine-ticks-list').getBoundingClientRect(), foot = document.querySelector('dialog footer').getBoundingClientRect(); "
                                                                                                      "return [list.height >= 110, foot.bottom <= innerHeight]; })()"), [True, True])
        person.key("Escape", 27)
        self.expect("and shuts the window next", person.read("!!document.querySelector('dialog')"), False)
        person.leave()

    def away(self):
        person = self.person("", 3)
        person.window(1440, 900)
        person.open("ru")
        lines = f"[...document.querySelectorAll('{Person.LINE}')].map((line) => Math.round(line.getBoundingClientRect().height))"
        [high, *_], stood = person.read(lines), person.read("__stood.at(-1)")
        person.act("strata", "hide")
        person.wait("document.querySelector('[data-t=\"engine-moves-hidden\"]')")
        time.sleep(.1)
        self.expect("a line put away lifts the table by that line and the room before it", person.read("__stood.at(-1)"), stood - high - 8)
        person.press('[data-t="engine-moves-hidden"]')
        person.wait(f"document.querySelectorAll('{Person.LINE}').length === 3")
        time.sleep(.1)
        self.expect("shown again, the table is where it was", person.read("__stood.at(-1)"), stood)
        for engine in ("strata", "ik-llama-cpp", "basalt"):
            person.act(engine, "hide")
            person.wait(f"!document.querySelector('{Person.LINE}[data-t-id=\"{engine}\"]')")
        self.expect("with every line put away the table stands at the top of the block", person.read("(() => { const [table, body] = ['.engine-ids-table', '.engine-ids-body'].map((what) => document.querySelector(what).getBoundingClientRect().top); "
                                                                                                    "return Math.round(table - body); })()"), 0)
        person.leave()


WALKS = {"eye": Eye, "hand": Hand}


def main(title="engine moves in Chrome", walks=WALKS, serve=lambda: PageController("engines", {})):
    """The walks of a test, all of them or the one asked for; test_js_engine_rows_chrome.py and test_js_system_page_chrome.py have their own. `serve`: what the page is
    opened from."""
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", choices=walks)
    asked.add_argument("--shots", type=Path)
    asked = asked.parse_args()
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    if asked.shots:
        asked.shots.mkdir(parents=True, exist_ok=True)
    walks = [walks[asked.only]] if asked.only else [*walks.values()]
    chrome, controller, problems = Chrome(binary), serve(), []
    try:
        for walk in walks:
            problems += walk(chrome, controller, asked.shots).run()
    finally:
        chrome.close()
        controller.shutdown()
    if problems:
        print(f"{title}: FAILED ({len(problems)})", *problems, sep="\n  - ")
        return 1
    print(f"{title} OK: {'; '.join(walk.SAYS for walk in walks)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
