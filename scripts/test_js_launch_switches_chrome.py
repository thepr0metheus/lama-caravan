#!/usr/bin/env python3
"""The two switches of the launch path, «Lock assembly» and «Power», seen and pressed in a real Chrome (#753): the look the owner took on 2026-12-27.

Which state a switch is in, and by which classes it is said, is held by value elsewhere (test_js_launch_safety.py), and the rules of the sheet by their
words (test_launch_panel_css.py). What stands on the screen, and how it gets there, only a browser knows. So the switches are drawn here by the page's own
modules over every stylesheet of it, and their colours are read off a picture of the screen, dot by dot, not off the rules.

The eye — every state there is, each as the owner took it (`Look`): the plate at the top while the switch is on and at the bottom while it is off, 4 px from
the frame; the frame of the switch's colour; amber on its way, hollow in trouble, faded where nothing may be pressed; nothing else drawn in the tile; the
words in their colour. In both themes, the tile alike at the machine's page and in the strip of a phone. The words of the six languages, with the figures
that make them longest, stand in two lines at most, inside their row, and the number of a try is never alone on a line.

The hand — the page's own block, drawn anew by the page's own means: the pointer lights a tile that may be pressed and leaves its frame its colour, and does
nothing to one that may not; the keyboard's place is seen; a press moves the plate between its two places, and the keyboard stays on the tile; the plate and
the lamp over the path blink as one and go on with their beat over a drawing; no press of somebody who may only look asks or starts anything, whatever a saved
assembly does; a person who asked for less motion sees every state at once and still.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_launch_switches_chrome.py [--only eye|hand] [--shots DIR] 3</dev/null 4</dev/null
"""
import argparse
import base64
import http.server
import json
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _page_in_chrome import LANGUAGES  # noqa: E402
from test_js_build_focus import BoardPage, Chrome, HARNESS as DRAFT  # noqa: E402
from test_js_page_chat_chrome import Runner as TalkPage  # noqa: E402


class Look:
    """What a person sees of a switch: where its plate stands, of what colour, hollow or not, the tile faded or not, and the colour of the words."""

    LOCK, POWER, GOOD, BUSY, BAD, WORDS = "var(--ui-build-engine)", "var(--ui-bad)", "var(--ui-good)", "var(--ui-busy)", "var(--ui-bad)", "var(--ui-muted)"
    OFF = "color-mix(in srgb, var(--ui-muted) 56%, var(--ui-well))"

    def __init__(self, place, plate, words=WORDS, hollow=False, faded=False):
        self.said = {"place": place, "plate": plate, "words": words, "hollow": hollow, "faded": faded}

    @classmethod
    def all(cls):
        """[(kind, state, may be pressed, the look)]: the owner's picture, state by state."""
        shut = [("power", state, False, cls("bottom", cls.OFF, faded=True)) for state in ("lockFirst", "place", "trust", "admin", "room", "standing", "unknown")]
        return [
            ("fix", "missing", False, cls("bottom", cls.OFF, faded=True)),
            ("fix", "lockable", True, cls("bottom", cls.OFF)),
            ("fix", "locked", True, cls("top", cls.LOCK)),
            ("fix", "locked", False, cls("top", cls.LOCK, faded=True)),
            *shut,
            ("power", "unknown", True, cls("bottom", cls.OFF)),
            ("power", "ready", True, cls("bottom", cls.OFF, cls.GOOD)),
            ("power", "starting", True, cls("top", cls.BUSY, cls.BUSY)),
            ("power", "starting", False, cls("top", cls.BUSY, cls.BUSY)),   # its start is being made: nothing to press, and it is watched
            ("power", "running", True, cls("top", cls.POWER, cls.GOOD)),
            ("power", "stopping", False, cls("bottom", cls.BUSY, cls.BUSY)),
            ("power", "retry", True, cls("bottom", cls.BUSY, cls.BUSY)),
            ("power", "failed", True, cls("bottom", cls.BAD, cls.BAD, hollow=True)),
            ("power", "failed", False, cls("bottom", cls.BAD, cls.BAD, hollow=True, faded=True)),
            ("power", "broken", True, cls("top", cls.BAD, cls.BAD, hollow=True)),
            # A saved assembly in the hands of somebody who may only look: the tile says what it does, faded, and not faded while it is on its way.
            ("power", "running", False, cls("top", cls.POWER, cls.GOOD, faded=True)),
            ("power", "broken", False, cls("top", cls.BAD, cls.BAD, hollow=True, faded=True)),
            ("power", "retry", False, cls("bottom", cls.BUSY, cls.BUSY)),
        ]


#: What both pages ask of a picture and of a switch. `dots` — a picture of the whole page, `at` — the colour at a place of the page, in its own px.
READER = r"""
window.__see = {
  box: (el) => { const r = el.getBoundingClientRect(); return { left: r.left + scrollX, top: r.top + scrollY, right: r.right + scrollX, bottom: r.bottom + scrollY, width: r.width, height: r.height }; },
  async take(png, scale) {
    const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob()), pen = new OffscreenCanvas(image.width, image.height).getContext("2d", { willReadFrequently: true });
    pen.drawImage(image, 0, 0);
    const { data } = pen.getImageData(0, 0, image.width, image.height);
    __see.at = (x, y) => { const i = 4 * (Math.floor(y * scale) * image.width + Math.floor(x * scale)); return [data[i], data[i + 1], data[i + 2]]; };
  },
  // A colour of the page as the screen shows it: whatever its rule says it in, the theme's own.
  colour(css) {
    const probe = document.body.appendChild(Object.assign(document.createElement("i"), { style: `color:${css}` })), pen = new OffscreenCanvas(1, 1).getContext("2d");
    pen.fillStyle = getComputedStyle(probe).color; probe.remove(); pen.fillRect(0, 0, 1, 1);
    return [...pen.getImageData(0, 0, 1, 1).data].slice(0, 3);
  },
  far: (a, b) => Math.max(...a.map((one, i) => Math.abs(one - b[i]))),
  mix: (a, b, share) => a.map((one, i) => one * share + b[i] * (1 - share)),
  // What is painted of a tile: the four sides of its frame, where the plate stands and how it is filled, and how much of the tile is neither it nor the ground.
  tile(el, look, tint) {
    const r = __see.box(el), well = __see.colour("var(--ui-well)"), under = __see.colour("var(--ui-ground)"), fade = look.faded ? .5 : 1, bad = [];
    const shown = (css) => __see.mix(__see.colour(css), well, fade), ground = __see.mix(under, well, fade), plate = shown(look.plate), frame = shown(tint);
    const is = (x, y, colour) => __see.far(__see.at(x, y), colour) <= 4, x = r.left + r.width / 2, y = r.top + r.height / 2;
    // The frame as this screen has it: 1.5 px thick, or 1 px where the screen has no half. A tile that stands between two dots has it a quarter of a px off.
    const edge = parseFloat(getComputedStyle(el).borderTopWidth), side = (dot) => [edge / 2, edge / 2 - .25, edge / 2 + .25].some((into) => is(...dot(into), frame));
    if (!(edge >= 1 && edge <= 1.5)) bad.push(`the frame is ${edge} px thick`);
    if (Math.abs(r.width - 30) > .1 || Math.abs(r.height - 34) > .1) bad.push(`the tile is ${r.width} × ${r.height}, not 30 × 34`);
    for (const [name, dot] of [["left", (into) => [r.left + into, y]], ["right", (into) => [r.right - into, y]], ["top", (into) => [x, r.top + into]], ["bottom", (into) => [x, r.bottom - into]]])
      if (!side(dot)) bad.push(`the frame at the ${name} is ${__see.at(...dot(edge / 2))}, not ${frame.map(Math.round)}`);
    // The plate along the tile's middle line, from inside the frame: the first and the last of its dots, and what is between them.
    const line = []; for (let at = r.top + 1.75; at < r.bottom - 1.5; at += .5) line.push([at, is(x, at, plate), is(x, at, ground)]);
    const drawn = line.filter(([, mine]) => mine).map(([at]) => at), from = drawn[0] - .25 - r.top - edge, to = r.bottom - edge - drawn.at(-1) - .25;
    if (!drawn.length) return [...bad, `no plate of ${plate.map(Math.round)} on the tile: ${line.filter((_, i) => i % 6 === 0).map(([at]) => __see.at(x, at).join(","))}`];
    const [near, far] = look.place === "top" ? [from, to] : [to, from];
    if (Math.abs(near - 4) > .6 || Math.abs(far - (r.height - 2 * edge - 16)) > .6) bad.push(`the plate stands ${from.toFixed(1)} px from the top and ${to.toFixed(1)} px from the bottom, and belongs at the ${look.place}`);
    // And across, at its own middle: 4 px from the frame at both ends. A hollow plate has its outline there.
    const across = []; for (let at = r.left + 1.75; at < r.right - 1.5; at += .5) if (is(at, (drawn[0] + drawn.at(-1)) / 2, plate)) across.push(at);
    const [left, right] = [across[0] - .25 - r.left - edge, r.right - edge - across.at(-1) - .25];
    if (!(Math.abs(left - 4) <= .6 && Math.abs(right - 4) <= .6)) bad.push(`the plate stands ${left.toFixed(1)} px from the left and ${right.toFixed(1)} px from the right, and belongs 4 px from both`);
    const between = line.filter(([at]) => at > drawn[0] + 2 && at < drawn.at(-1) - 2);
    if (!between.length || !between.every(([, mine, empty]) => (look.hollow ? empty : mine))) bad.push(look.hollow ? "the plate is not hollow" : "the plate is not solid");
    let other = 0, all = 0;
    for (let ax = r.left + 3; ax < r.right - 3; ax += .5) for (let ay = r.top + 3; ay < r.bottom - 3; ay += .5) { all += 1; if (!is(ax, ay, plate) && !is(ax, ay, ground)) other += 1; }
    if (other / all > .04) bad.push(`${Math.round(other / all * 100)} % of the tile is neither its plate nor its ground: something else is drawn there`);
    return bad;
  },
};
"""

#: The path's own column with nothing in it but one switch, as many times as there are states, drawn by the module that draws it on every page.
EYE = r"""<!doctype html><html data-theme="dark"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">%LINKS%
<style>body{margin:0;padding:12px;height:auto;overflow:visible;background:var(--panel)} main{display:grid;grid-template-columns:repeat(auto-fill,272px);gap:8px;margin:0;padding:0}
main .machine-build.is-path{display:block;width:272px;border:0;overflow:hidden} main .launch-path{contain:none;height:auto}</style></head><body><main></main><script>%READER%</script>
<script type="module">
try {
  const { setLang, initLanguage } = await import("/static/js/i18n.js");
  const { LaunchPath } = await import("/static/js/launch-path.js");
  const { SwitchState } = await import("/static/js/launch-switch-state.js");
  await initLanguage();
  const node = (kind) => LaunchPath.NODES.find((one) => one.switch === kind);
  const draw = (states) => { document.querySelector("main").innerHTML = states.map((state, i) => `<section class="machine-build is-path"><nav class="launch-path"><div class="launch-path-nodes"><div class="launch-path-rail">`
    + `${LaunchPath.switchHtml(node(state.kind), { [state.kind]: state, key: `k${i}`, open: true, shown: "" })}</div></div></nav></section>`).join(""); };
  const all = (what) => [...document.querySelectorAll(what)];
  Object.assign(__see, {
    names: () => Object.keys(SwitchState.LOOKS),
    async show(theme, lang, cases) {
      document.documentElement.dataset.theme = theme;
      await setLang(lang);
      draw(cases.map(([kind, state, live]) => new SwitchState(kind, state, { attrs: live ? "data-x" : "" })));
    },
    looks: (cases) => all(".launch-safety-switch").flatMap((one, i) => { const [kind, state, live, look] = cases[i], tint = `var(${kind === "fix" ? "--ui-build-engine" : "--ui-bad"})`, line = one.querySelector(".launch-safety-state");
      const bad = __see.tile(one.querySelector(".launch-safety-toggle"), look, tint);
      if (__see.far(__see.colour(getComputedStyle(line).color), __see.colour(look.words)) > 1) bad.push(`the words are ${getComputedStyle(line).color}`);
      return bad.map((what) => `${kind} ${state}${live ? "" : ", shut"}: ${what}`); }),
    // The longest line of each state: what a start adds to it, a place or the number of a try.
    async say(lang) {
      await setLang(lang);
      const said = (state, words) => new SwitchState("power", state, { attrs: "data-x", words });
      draw([...Object.keys(SwitchState.LOOKS).map((state) => new SwitchState(["missing", "lockable", "locked"].includes(state) ? "fix" : "power", state)),
        said("ready", SwitchState.readyWords("GPU 0 · GPU 1")), said("starting", SwitchState.startingWords({ pct: 44, left: "~20 s" })), said("retry", SwitchState.retryWords({ try: 2 }))]);
    },
    words: () => all(".launch-path-switch").flatMap((row) => {
      const bad = [], line = row.querySelector(".launch-safety-state"), label = row.querySelector(".launch-safety-label"), text = line.firstChild, tile = row.querySelector(".launch-safety-toggle").getBoundingClientRect();
      const lines = Math.round(line.getBoundingClientRect().height / parseFloat(getComputedStyle(line).lineHeight)), room = row.getBoundingClientRect(), place = document.createRange();
      const tall = Object.assign(line.cloneNode(true), { style: "display:block;overflow:visible" }); line.after(tall); const whole = Math.round(tall.getBoundingClientRect().height / parseFloat(getComputedStyle(tall).lineHeight)); tall.remove();
      if (whole > 2 || lines !== whole) bad.push(`takes ${whole} lines, ${lines} of them are seen`);
      if (label.scrollWidth > label.clientWidth) bad.push("its label is cut");
      if (line.scrollWidth > line.clientWidth || line.getBoundingClientRect().right > room.right || line.getBoundingClientRect().left < tile.right) bad.push("goes out of its room");
      if (tile.width !== 30 || tile.height !== 34) bad.push(`its tile is ${tile.width} × ${tile.height}`);
      if (row.querySelector(".launch-safety-toggle").dataset.tState === "retry" && /\d/.test(text.data)) {   // a try with its number: on one line with the word it counts
        const top = (i) => { place.setStart(text, i); place.setEnd(text, i + 1); return place.getBoundingClientRect().top; }, number = text.data.search(/\d/), word = text.data.slice(0, number).trimEnd().length - 1;
        if (word < 0 || Math.abs(top(number) - top(word)) > 2) bad.push("its number is not on the line of its word");
      }
      return bad.map((what) => `«${text.data}» ${what}`);
    }),
    height: () => Math.ceil(document.body.getBoundingClientRect().height),
  });
} catch (error) { window.__failed = String(error?.stack || error); }
window.__ready = true;
</script></body></html>
"""

#: The hand's part of a page: what moved on a switch and how, what blinks, who has the keyboard.
WATCH = r"""
(() => {
  const one = (kind) => document.querySelector(`.launch-safety-switch.is-${kind}`), plate = (kind) => one(kind)?.querySelector(".launch-safety-plate"), moves = [];
  let goes = [];
  document.addEventListener("transitionrun", ({ target, propertyName }) => {
    if (target.closest(".launch-safety-switch")) goes.push(propertyName);
    if (propertyName !== "bottom" || !target.matches(".launch-safety-plate")) return;
    // A key frame is given in the rule's own words: 4 px at the bottom, a sum of the whole height at the top.
    const { effect } = target.getAnimations().find((move) => move.transitionProperty === "bottom"), [from, to] = effect.getKeyframes().map((frame) => (frame.bottom === "4px" ? "bottom" : "top"));
    moves.push([target.closest(".is-power") ? "power" : "fix", from, to, effect.getTiming().duration]);
  }, true);
  Object.assign(__see, {
    toggle: (kind) => { const r = one(kind).querySelector(".launch-safety-toggle").getBoundingClientRect(); return { left: r.left, top: r.top, width: r.width, height: r.height }; },
    state: (kind) => one(kind).querySelector(".launch-safety-toggle").dataset.tState,
    keyboard: () => document.activeElement?.dataset?.tId?.split(":").at(-1) || document.activeElement?.tagName,
    moved: () => moves.splice(0),
    // Everything of a switch that went over to another look since the last time it was asked: the plate, a ground, a colour.
    went: () => { const all = goes; goes = []; return [...new Set(all)]; },
    // The beat of what blinks on the path: when each of the two lit first — null, it has not yet: Chrome gives a blink its start with a frame —, and how
    // bright they are now.
    beats: () => [plate("power"), document.querySelector(".launch-path-lamp")].map((el) => el.getAnimations().filter((move) => move.animationName).map((move) => [move.animationName, move.startTime === null ? null : Math.round(move.startTime)])),
    bright: () => [plate("power"), document.querySelector(".launch-path-lamp")].map((el) => Number(getComputedStyle(el).opacity).toFixed(2)),
    mark: () => { plate("power").__seen = true; }, marked: () => plate("power").__seen === true,
    // The ground of a tile, where its plate is not, and its frame.
    ground: (kind) => { const r = __see.box(one(kind).querySelector(".launch-safety-toggle")), low = one(kind).matches(".is-on"); return __see.at(r.left + r.width / 2, low ? r.bottom - 6 : r.top + 6); },
    frame: (kind) => { const r = __see.box(one(kind).querySelector(".launch-safety-toggle")); return [__see.at(r.left + .75, r.top + 17), __see.at(r.left + 15, r.top + .75)]; },
    ring: (kind) => { const r = __see.box(one(kind).querySelector(".launch-safety-toggle")); return [__see.at(r.left - 3, r.top + 17), __see.at(r.left + 15, r.bottom + 3)]; },
  });
})()
"""


class Screen:
    """One page in Chrome, and what is asked of it."""

    SCALE = 2

    def __init__(self, chrome, where, shots=None):
        self.chrome, self.where, self.shots, self.problems = chrome, where, shots, []

    def window(self, width, height):
        self.chrome.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": self.SCALE, "mobile": False})

    def still(self, on):
        self.chrome.call("Emulation.setEmulatedMedia", {"features": [{"name": "prefers-reduced-motion", "value": "reduce" if on else ""}]})

    def up(self):
        for _ in range(300):
            if self.chrome.eval("window.__ready === true"):
                break
            time.sleep(.03)
        failed = self.chrome.eval("window.__failed || (window.__ready ? '' : 'the test page did not come up')")
        if failed:
            raise RuntimeError(failed)

    def see(self, words):
        return self.chrome.eval(f"window.__see.{words}")

    def picture(self, name=None):
        """The screen's dots given to the page to read; kept as a file where `--shots` asks. Chrome may give a picture before it has painted every
        row of it: one is taken until it comes out the same twice, five times at most, for what blinks never does."""
        png = None
        for _ in range(5):
            last, png = png, self.chrome.call("Page.captureScreenshot", {"format": "png"})["data"]
            if png == last:
                break
        if name and self.shots:
            (self.shots / f"{name}.png").write_bytes(base64.b64decode(png))
        self.see(f"take({json.dumps(png)}, {self.SCALE})")

    def expect(self, what, got, want):
        if got != want:
            self.problems.append(f"{self.where}: {what}: {got!r}, expected {want!r}")

    def until(self, what, words, want):
        end = time.monotonic() + 8
        while time.monotonic() < end:
            if self.see(words) == want:
                return
            time.sleep(.03)
        raise RuntimeError(f"{self.where}: {what}: {words} never said {want!r}, but {self.see(words)!r}")


class Eye(Screen):
    """Every state, as the owner took it."""

    def run(self):
        self.still(True)   # an amber plate stays lit, so its colour is one
        cases = [[kind, state, live, look.said] for kind, state, live, look in Look.all()]
        self.expect("every state has the look the owner took", sorted({one[1] for one in cases}), sorted(self.see("names()")))
        for theme in ("dark", "llm"):
            for width, place in ((900, "page"), (390, "phone")):
                self.window(width, 900)
                self.see(f"show({json.dumps(theme)}, 'ru', {json.dumps(cases)})")
                self.window(width, self.see("height()"))   # the window is as high as the page: a row beyond its edge may come into a picture unpainted
                self.picture(f"eye-{theme}-{place}")
                self.problems += [f"{self.where}, {theme}, {place}: {line}" for line in self.see(f"looks({json.dumps(cases)})")]
        for lang in LANGUAGES:
            for width in (900, 390, 340):
                self.window(width, 900)
                self.see(f"say({json.dumps(lang)})")
                self.problems += [f"{self.where}, {lang}, {width} px: {line}" for line in self.see("words()")]
        return self.problems


class Hand(Screen):
    """What a press, a pointer and a drawing do. `kind`: the switch at hand."""

    kind = "power"
    TINT = {"fix": Look.LOCK, "power": Look.POWER}

    def point(self, x, y, kind="mouseMoved", **more):
        self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, **more})

    def middle(self, selector=None):
        r = self.chrome.eval(f"(({{ left, top, width, height }}) => ({{ left, top, width, height }}))(document.querySelector({json.dumps(selector)}).getBoundingClientRect())") if selector else self.see(f"toggle({json.dumps(self.kind)})")
        return r["left"] + r["width"] / 2, r["top"] + r["height"] / 2

    def click(self, selector=None):
        x, y = self.middle(selector)
        self.point(x, y)
        self.point(x, y, "mousePressed", button="left", buttons=1, clickCount=1)
        self.point(x, y, "mouseReleased", button="left", clickCount=1)

    def pointer(self, may):
        """The pointer over the tile, and away again."""
        def seen():
            time.sleep(.25)   # the ground goes over in .16 s
            self.picture()
            return self.see(f"ground({json.dumps(self.kind)})"), self.see(f"frame({json.dumps(self.kind)})")
        self.point(2, 2)
        ground, frame = seen()
        self.point(*self.middle())
        lit, same = seen()
        self.point(2, 2)
        self.expect(f"the tile {'is lit' if may else 'does nothing'} under the pointer", sum(lit) > sum(ground) + 8, may)
        self.expect("the frame keeps its colour under the pointer", same, frame)

    def tab_to(self):
        for _ in range(60):
            if self.see("keyboard()") == self.kind and self.chrome.eval("document.activeElement.matches('.launch-safety-toggle')"):
                break
            self.chrome.key("Tab", 9)
        self.picture()
        tint = self.see("colour('var(--ui-act-strong)')")
        self.expect("the keyboard's place is seen round the tile", [max(abs(a - b) for a, b in zip(dot, tint)) <= 4 for dot in self.see(f"ring({json.dumps(self.kind)})")], [True, True])


class Lock(Hand):
    """The lock of a new build: the builder of the page, and the press that is its own."""

    kind = "fix"

    def run(self):
        self.window(1440, 900)
        self.chrome.eval(WATCH)
        self.expect("the lock may be pressed once an engine and a quant stand", self.see("state('fix')"), "lockable")
        self.pointer(True)
        self.tab_to()
        self.see("moved()")
        self.click()
        self.until("a press locks the assembly", "state('fix')", "locked")
        self.until("the plate goes up", "moved()", [["fix", "bottom", "top", 240]])
        self.expect("the keyboard stays on the tile", self.see("keyboard()"), "fix")
        self.chrome.key(" ", 32)
        self.until("Space releases it", "state('fix')", "lockable")
        self.until("the plate goes down", "moved()", [["fix", "top", "bottom", 240]])
        self.expect("the keyboard stays on the tile", self.see("keyboard()"), "fix")
        self.still(True)
        self.point(2, 2)
        self.see("went()")
        self.click()
        self.until("less motion: a press locks the assembly", "state('fix')", "locked")
        time.sleep(.1)
        self.expect("less motion: the tile is lit and the plate stands at its place at once, and nothing of the switch goes over", self.see("went()"), [])
        self.still(False)
        return self.problems


class Power(Hand):
    """The power of a saved assembly: its machine tells what it does, the page is drawn anew with every word of it."""

    def __init__(self, page, *rest):
        super().__init__(page.chrome, *rest)
        self.page = page

    def tells(self, phase, state):
        """The machine says another phase, and the page reads it."""
        self.page.caravan.phase = phase
        self.page.ask("read()")
        self.until(f"the machine says «{phase}»", "state('power')", state)

    def answer(self, yes):
        """The page's own question about a start or a stop, answered with the mouse."""
        for _ in range(100):
            if self.page.ask("asks()"):
                break
            time.sleep(.03)
        time.sleep(.15)
        self.click("#confirmDelete" if yes else "#confirmCancel")

    def run(self):
        self.page.open(1440, 900, lang="ru", still=1)
        self.window(1440, 900)
        self.chrome.eval(READER)
        self.chrome.eval(WATCH)
        self.expect("a build that stands may be started", self.see("state('power')"), "ready")
        self.pointer(True)
        self.tab_to()
        self.click()
        self.answer(False)
        self.until("«Cancel» gives the keyboard back to the tile", "keyboard()", "power")
        self.see("moved()")

        self.tells("starting", "starting")
        self.until("a start takes the plate up", "moved()", [["power", "bottom", "top", 240]])
        self.beat("a start")
        self.tells("running", "running")
        self.expect("it runs: the plate is up already, and nothing blinks", [self.see("moved()"), self.see("beats()")], [[], [[], []]])

        self.click()
        self.answer(True)
        self.until("a stop is on its way", "state('power')", "stopping")
        self.until("a stop takes the plate down", "moved()", [["power", "top", "bottom", 240]])
        self.expect("the keyboard stays on the tile, which takes no press now", self.see("keyboard()"), "power")
        self.beat("a stop")
        self.pointer(False)
        self.tells("stopped", "ready")
        self.expect("it stands: the plate is down already, and nothing blinks", [self.see("moved()"), self.see("beats()")], [[], [[], []]])

        self.viewer()

        self.still(True)
        self.tells("starting", "starting")
        time.sleep(.1)
        self.expect("less motion: a start is seen at once, and its plate stays lit", [self.see("moved()"), self.see("beats()"), self.see("bright()")], [[], [[], []], ["1.00", "1.00"]])
        self.still(False)
        return self.problems

    def looks(self, role):
        """Who looks turns into another while the page is open: the next drawing knows it."""
        self.chrome.eval(f"import('/static/js/state.js').then(({{ ui }}) => {{ ui.accountRole = {json.dumps(role)}; }})")
        self.page.ask("draw()")

    def viewer(self):
        """Somebody who may only look, at the same assembly: whatever it does, no press of theirs asks anything, and the tile does not light under the pointer."""
        self.looks("viewer")
        for phase, state, keeps in (("stopped", "admin", False), ("running", "running", False), ("broken", "broken", False), ("error", "failed", False),
                                    ("starting", "starting", True), ("retry", "retry", True)):
            self.tells(phase, state)
            self.point(2, 2)
            self.pointer(False)
            self.click()
            held = self.chrome.eval("(() => { const tile = document.querySelector('.launch-safety-switch.is-power .launch-safety-toggle'); document.activeElement.blur(); tile.focus(); return document.activeElement === tile; })()")
            for key, code in (("Enter", 13), (" ", 32)):
                self.chrome.key(key, code)
            time.sleep(.2)
            self.expect(f"a viewer, «{state}»: a click, Enter and Space ask nothing and start nothing", [held, self.page.ask("asks()"), self.see("state('power')"), self.page.caravan.phase], [keeps, "", state, phase])
        self.tells("stopped", "admin")
        self.looks("admin")
        self.expect("an administrator again: the press is back", self.see("state('power')"), "ready")
        self.see("moved()")

    def beat(self, what):
        """The plate and the lamp of the state line lit at once, and a drawing in the middle of a blink begins nothing again."""
        first = self.see("beats()")
        self.expect(f"{what}: the plate and the lamp blink as one", [first[0], [name for name, _ in first[0]]], [first[1], ["launch-led-blink"]])
        self.expect(f"{what}: their beat is told at once, before a frame gives each its own", [at for _, at in first[0]].count(None), 0)
        for _ in range(3):
            self.see("mark()")
            time.sleep(.37)
            self.page.ask("draw()")
            self.expect(f"{what}: the page was drawn anew, and its blink goes on", [self.see("marked()"), self.see("beats()")], [False, first])
        self.expect(f"{what}: both are as bright at any moment", len(set(self.see("bright()"))), 1)


class Runner:
    def __init__(self, only, shots):
        self.binary, self.only, self.shots = Chrome.find(), only, shots

    def page(self, chrome, folder, html):
        """A page of the test over this tree, open in `chrome`; the server that gives it."""
        harness = Path(folder) / "page.html"
        harness.write_text(html.replace("%LINKS%", BoardPage.links()).replace("%READER%", READER), encoding="utf-8")
        http.server.ThreadingHTTPServer.request_queue_size = 512
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), BoardPage)
        server.daemon_threads, server.harness = True, harness
        threading.Thread(target=server.serve_forever, daemon=True).start()
        chrome.call("Page.navigate", {"url": BoardPage.machine_url(server)})
        return server

    def one(self, html, look):
        with tempfile.TemporaryDirectory(prefix="caravan-switches-page-") as folder:
            chrome = Chrome(self.binary)
            server = None
            try:
                chrome.open("about:blank")
                server = self.page(chrome, folder, html)
                look.chrome = chrome
                look.up()
                return look.run()
            except RuntimeError as error:
                return [*look.problems, str(error)]
            finally:
                chrome.close()
                if server:
                    server.shutdown()

    def power(self):
        kept = []

        def hand(page):
            power = Power(page, "the power", self.shots)
            kept.append(power)
            return power.run()
        found = TalkPage().in_chrome(hand)
        return found if found is kept[0].problems else [*kept[0].problems, *found]

    def run(self):
        if not self.binary:
            print("SKIPPED: Chrome not found")
            return 0
        problems = []
        if self.only != "hand":
            problems += self.one(EYE, Eye(None, "the eye", self.shots))
        if self.only != "eye":
            # The draft's page gives its own `setInterval`-less drawing: the lock's press is the page's.
            problems += self.one(DRAFT.replace("</head>", f"<script>{READER}</script></head>"), Lock(None, "the lock", self.shots))
            problems += self.power()
        if problems:
            print(f"launch switches FAILED ({len(problems)}):\n  - " + "\n  - ".join(problems))
            return 1
        print("launch switches OK: " + " ".join(said for only, said in (
            ("hand", f"{len(Look.all())} looks of both switches as the owner took them, in two themes, on a page and on a phone; the words of {len(LANGUAGES)} languages whole at three widths."),
            ("eye", "The pointer, the keyboard, a press, the way of the plate, one beat over every drawing, and all of it still for less motion.")) if self.only != only))
        return 0


if __name__ == "__main__":
    asked = argparse.ArgumentParser(description="The two switches of the launch path in a real Chrome.")
    asked.add_argument("--only", choices=("eye", "hand"))
    asked.add_argument("--shots", type=Path)
    said = asked.parse_args()
    if said.shots:
        said.shots.mkdir(parents=True, exist_ok=True)
    sys.exit(Runner(said.only, said.shots).run())
