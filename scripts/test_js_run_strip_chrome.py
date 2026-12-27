#!/usr/bin/env python3
"""The strip of the last day under the cards of an on-demand group, and since when an assembly works, in a real Chrome (issue #737).

What the strip says and which run is which segment is held by value in node (test_js_run_strip.py; the rows' times — test_js_builds_rows.py; their order —
test_js_on_demand_list.py). Where all that stands, whether an eye tells it apart and what the page does under a person's mouse and keyboard only a browser
knows. So the machine's page is opened in a real headless Chrome: index.html with its modules and stylesheets from this tree, over what a made-up
controller answers (`Hotel`), and the page's own beat reads it.

`--only eye`: windows 340, 660, 930 and 1432 px wide, in six languages and both themes:
  * every segment lies inside the strip and is at least a point wide, the one of the last minute too; runs of one time share the height, none on another;
  * a run that is over, one that goes on, a time nobody can speak of and one when nobody ran are told apart on the pixels of the screen;
  * the words under the strip are seen whole, the longest of them in the narrowest window too; of a run the name gives way there, never its hours;
  * the time of a row stands whole on one line: beside the author, or under it where the two do not fit; a line never begins with the point between them.
    One as long as a year ago takes two lines in the narrowest window and is not cut;
  * nothing of the drawer goes out of it.

`--only hand`: one person's way through the drawer:
  * the mouse on a segment lights every run of its assembly and says this one; on a row of the list — all its runs and their sum; away from both the sum
    of the day is back;
  * the keyboard comes to the strip by Tab, walks its marks by the arrows, Home and End, and stays there while the page is written anew;
  * two minutes of the controller's clock with the group's «⋯» open: the head, its menu, the strip and the row of a model that works are the same elements,
    the menu is open and has the keyboard, the time has grown;
  * a folded group keeps its strip; a press on the strip folds nothing;
  * the day is asked once the drawer is open and once more when a run begins or ends, and never on the beat;
  * a machine that falls silent keeps its strip, hatched from its last report; no row changes its place;
  * the frame of a drag covers the strip with the group;
  * in a document read from the right the strip lies mirrored with no word of code about it (the page has no such language: the owner, 2026-11-07).

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_run_strip_chrome.py [--only eye|hand] [--shots DIR]
"""
import argparse
import base64
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _page_in_chrome import LANGUAGES, PageController, PageInChrome  # noqa: E402
from test_js_build_focus import Chrome  # noqa: E402

MINUTE, HOUR, DAY = 60, 3600, 86400


class Hotel:
    """What the controller says of a machine with a group on each of its two cards, an assembly of no group, and the last day of all of them. A person's
    presses change nothing here: what happens to the assemblies is done by `start`, `stop` and `silent`."""

    #: An assembly's id → its model, author, quant, card and MiB on it.
    BUILDS = {"whiskey": ("Whiskey-7B-Instruct-Vision", "a-publisher-with-a-long-name", "Q4_K_M", 1, 8100), "sierra": ("Sierra-9B", "quillworks", "Q4_K_M", 1, 9000),
              "tango": ("Tango-4B-Instruct-Vision-Thinking", "oakfield", "Q8_0", 1, 5200), "victor": ("Victor-1B", "oakfield", "Q6_K", 1, 1300),
              "uniform": ("Uniform-2B", "birchlab", "Q8_0", 1, 2600), "xray": ("Xray-3B", "oakfield", "Q8_0", 0, 3900), "yankee": ("Yankee-3B", "birchlab", "Q6_K", 0, 3100),
              "oscar": ("Oscar-2B", "birchlab", "Q8_0", 1, 2500)}
    GROUPS = {"g0": (0, ("yankee", "xray")), "g1": (1, ("victor", "uniform", "tango", "whiskey", "sierra"))}
    CARDS = {0: ("NVIDIA GeForce RTX 3090", 24576), 1: ("NVIDIA GeForce RTX 5090", 32607)}

    def __init__(self, since=40 * HOUR, crowd=0, ahead=0):
        self.ahead = ahead         # how far the controller's clock is from this computer's, seconds
        self.born = time.time()    # the moment the made-up day is counted from
        self.revision = 1
        self.since = self.born - since
        self.quiet = None          # when the machine reported last, for one that is silent
        self.gaps = [{"from": self.born - 18 * HOUR, "to": self.born - 17.2 * HOUR, "silent": "machine"}]
        self.runs = [
            self.run("xray", 88 * HOUR, None), self.run("yankee", 12 * HOUR, 9 * HOUR),
            self.run("oscar", 23 * HOUR, 21.5 * HOUR), self.run("papa", 21 * HOUR, 20 * HOUR, name="Papa-3B-Instruct", former=True), self.run("uniform", None, 16 * HOUR),
            self.run("sierra", 15 * HOUR, 9 * HOUR), self.run("whiskey", 8 * HOUR, 6.75 * HOUR), self.run("tango", 5 * HOUR + 70, 5 * HOUR),
            self.run("sierra", 4 * HOUR + 3 * MINUTE + 20, None)]
        # A model that falls and is started again and again: many runs of a minute, one after another.
        self.runs += [self.run("tango", 6.5 * HOUR - at * MINUTE, 6.5 * HOUR - at * MINUTE - 50) for at in range(crowd)]

    def run(self, cell, begun, over, name=None, former=False):
        """A run that began and ended so many seconds before the made-up day's end; `begun` None — nobody heard its beginning."""
        card = 1 if cell not in self.BUILDS else self.BUILDS[cell][3]
        return {"cellId": cell, "name": name or self.BUILDS[cell][0], "cards": [card], "from": None if begun is None else round(self.born - begun),
                "to": None if over is None else round(self.born - over), "former": former}

    def now(self):
        return time.time() + self.ahead

    # ── what happens to the assemblies
    def stop(self, cell):
        next(run for run in self.runs if run["cellId"] == cell and run["to"] is None)["to"] = round(self.now())
        self.revision += 1

    def start(self, cell):
        self.runs.append({**self.run(cell, 0, None), "from": round(self.now())})
        self.revision += 1

    def silent(self, ago):
        """The machine reported last so many seconds ago, and nobody has heard it since."""
        self.quiet = self.now() - ago

    # ── what the page asks for
    def last_of(self, cell):
        return max((run for run in self.runs if run["cellId"] == cell), key=lambda run: run["to"] or float("inf"), default=None)

    def server(self, cell):
        model, author, quant, card, mib = self.BUILDS[cell]
        last, said = self.last_of(cell), {}
        on = last is not None and last["to"] is None
        if last is None:
            said = {"lastStop": {"state": "never"}}
        elif not on:
            said = {"lastStop": {"state": "known", "at": last["to"], **({} if last["from"] is None else {"from": last["from"]})}}
        return {"cellId": cell, "phase": "running" if on else "stopped", "slotConfig": {"RUNNER": "llama-server", "MODEL_FILE": f"{model}/{author}/{quant}/model.gguf"},
                "gpuMem": {str(card): mib} if on else {}, "gpuIndexes": [card] if on else [], **({"startedAt": last["from"]} if on else {}), **said}

    def topology(self, _query):
        servers = [self.server(cell) for cell in self.BUILDS]
        used = {card: 400 + sum(sum(one["gpuMem"].values()) for one in servers if one["gpuIndexes"] == [card]) for card in self.CARDS}
        node = {"id": "hotel", "name": "render-box", "ip": "10.0.0.5", "platform": "linux", "role": "host", "online": self.quiet is None, "lastSeen": self.quiet or self.now() - 1,
                "gpus": [{"index": card, "name": name, "memoryTotalMiB": str(total), "memoryUsedMiB": str(used[card]), "memoryFreeMiB": str(total - used[card])}
                         for card, (name, total) in self.CARDS.items()],
                "cpu": {"ram": {"totalGb": 125.5, "usedGb": 24}}, "engines": [], "servers": servers, "entryModels": [], "runsRevision": f"r{self.revision}"}
        return {"ok": True, "time": self.now(), "nodes": [node], "routers": [{"id": "router:default", "outputs": []}], "pools": [], "cloudAccounts": [], "clients": [],
                "assignments": {}, "proxies": []}

    def member(self, cell):
        """An assembly as its group says it: by what its machine reports, and not known once the machine is silent."""
        last = self.last_of(cell)
        on = last is not None and last["to"] is None
        state = "unknown" if self.quiet else "ready" if on else "stopped"
        return {"cellId": cell, "name": self.BUILDS[cell][0], "mark": "open" if on else "held", "run": {"state": state, "card": self.BUILDS[cell][3] if on else None, "error": None, "revision": "r"}}

    def groups(self, _query):
        return {"ok": True, "time": self.now(), "groups": [{"id": group, "hostId": "hotel", "cards": [card], "sliceMinutes": 5, "waitSeconds": 10, "on": True, "heldBy": [],
                                                            "cells": [self.member(cell) for cell in cells]} for group, (card, cells) in self.GROUPS.items()]}

    def day(self, _query):
        return {"ok": True, "hostId": "hotel", "revision": f"r{self.revision}", "since": self.since, "heard": self.quiet or self.now() - 1, "speaks": 180, "failed": False,
                "unreadable": 0, "runs": self.runs, "gaps": self.gaps}

    @property
    def said(self):
        return {"/api/topology": self.topology, "/api/on-demand/groups": self.groups, "/api/machine-runs": self.day,
                "/api/system-monitor": lambda _query: {"ok": True, "now": self.now(), "latest": {}},
                "/api/state": {"ok": True, "models": [], "artifacts": [], "runners": [{"id": "llama-server", "icon": "🦙", "formats": ["gguf"]}]}}


#: What the test reads off the page.
EYE = r"""
window.eye = {
  box: (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, wide: r.width, high: r.height }; },
  all: (what, from = document) => [...from.querySelectorAll(what)],
  one: (what, from = document) => from.querySelector(what),
  drawer: () => eye.one(".machine-builds"),
  strip: (group) => eye.one(`.run-strip[data-run-strip="${group}"]`),
  bar: (group) => eye.one(".run-bar", eye.strip(group)),
  row: (cell) => eye.one(`.machine-builds [data-machine-pick="${cell}"]`),
  head: (group) => eye.one(`[data-t="on-demand-list-group"][data-t-id="${group}"]`),
  // Whether words are seen whole: nothing of them is cut off, they stand on one line, and what lies over their middle is they.
  whole(el) {
    const words = document.createRange(); words.selectNodeContents(el);
    const ink = eye.box(words), lines = new Set([...words.getClientRects()].map((r) => Math.round(r.top))).size;
    for (let box = el; box && box !== document.body; box = box.parentElement) {
      const r = eye.box(box), s = getComputedStyle(box);
      if (s.overflowX !== "visible" && (ink.right > r.right + 1 || ink.left < r.left - 1)) return `cut by ${box.className || box.tagName}`;
    }
    return lines === 1 ? "" : `on ${lines} lines`;
  },
  // What stands under a strip: its parts, the words' own where they have a name of their own, and why one of them is not seen whole.
  parts: (line) => [...line.children].flatMap((el) => (el.localName === "b" ? [...el.children] : [el])).map((el) => [el.localName, el.textContent, eye.whole(el)]),
  strips: () => eye.all(".run-strip").map((strip) => {
    const bar = eye.one(".run-bar", strip), at = eye.box(bar);
    const marks = [...bar.children].map((el) => { const r = eye.box(el); return { of: el.dataset.runOf ?? null, gap: el.dataset.runGap ?? null, look: el.className, row: el.style.getPropertyValue("--row"),
      left: r.left - at.left, right: r.right - at.left, top: r.top - at.top, bottom: r.bottom - at.top }; });
    const line = eye.one(".run-line", strip);
    return { id: strip.dataset.runStrip, wide: at.wide, high: at.high, marks, words: eye.one("b", line).textContent, hint: eye.one("b", line).title, say: bar.getAttribute("aria-valuetext"),
      torn: eye.parts(line).filter(([, , why]) => why) };
  }),
  lit: (group) => eye.strips().find((strip) => strip.id === group).marks.filter((mark) => mark.look === "is-lit").map((mark) => mark.of ?? mark.gap),
  words: (group) => eye.strips().find((strip) => strip.id === group).words,
  rows: () => eye.all(".machine-builds .build-line").filter((el) => el.getClientRects().length).map((el) => {
    const who = eye.one(".build-who", el), when = eye.one(".build-when time", el), text = eye.one(".build-text", el), figure = eye.one(".build-data", el);
    const point = when && getComputedStyle(when.parentElement, "::before").content.replaceAll('"', ""), edge = eye.box(text).left;
    return { id: eye.one("[data-machine-pick]", el).dataset.machinePick, when: when?.textContent ?? "", torn: when ? eye.whole(when) : "", hint: eye.one("[data-machine-pick]", el).title,
      under: !!(who && when) && eye.box(when).top > eye.box(who).top + 4, first: who ? eye.box(who).left + 13 - edge : 0,
      // The point before a place at the head of its line lies past the edge of the words, where it is cut off.
      pointed: !!when && point === "·" && eye.box(when).left - 13 > edge - 1 && eye.box(when).top > (who ? eye.box(who).top + 4 : -1) && !!who,
      over: when && figure ? Math.max(0, eye.box(when).right - eye.box(figure).left) : 0 };
  }),
  ids: () => eye.rows().map((row) => row.id),
  // What of the drawer goes out of it sideways.
  out() {
    const panel = eye.box(eye.drawer());
    return eye.all("*", eye.drawer()).filter((el) => el.checkVisibility() && !el.closest("[hidden], .sr-only, menu, .run-bar") && getComputedStyle(el).position !== "absolute")
      .filter((el) => { const r = eye.box(el); return r.wide && (r.right > panel.right + 1 || r.left < panel.left - 1); }).map((el) => el.className || el.tagName).slice(0, 4);
  },
  // The colours of the screen under a box of the page, read off a picture of it: `[r, g, b]` each, the commonest first.
  async colours(picture, { left, top, right, bottom }) {
    const image = new Image(); image.src = "data:image/png;base64," + picture; await image.decode();
    const pen = Object.assign(document.createElement("canvas"), { width: image.width, height: image.height }).getContext("2d", { willReadFrequently: true });
    pen.drawImage(image, 0, 0);
    const scale = image.width / innerWidth, x = Math.ceil(left * scale), y = Math.ceil(top * scale);
    const { data } = pen.getImageData(x, y, Math.max(1, Math.floor(right * scale) - x), Math.max(1, Math.floor(bottom * scale) - y)), seen = new Map();
    for (let i = 0; i < data.length; i += 4) { const key = data.slice(i, i + 3).join(); seen.set(key, (seen.get(key) || 0) + 1); }
    return [...seen].sort((a, b) => b[1] - a[1]).map(([key]) => key.split(",").map(Number));
  },
  still: async () => {
    await document.fonts.ready;
    await Promise.all(document.getAnimations().filter((one) => one instanceof CSSTransition).map((one) => one.finished.catch(() => {})));
    return new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))));
  },
};
"""


class Person(PageInChrome):
    """The machine's page with its drawer of assemblies open, and a person's hand on it: Chrome's own mouse and keys."""

    #: The day came, and with it a strip under each group.
    READ = "document.querySelectorAll('.machine-builds .run-strip').length === 2 && eye.strips().every((strip) => strip.marks.length)"

    def __init__(self, chrome, world):
        self.world = world
        self.controller = PageController("machine", world.said, file="index.html")
        super().__init__(chrome, self.controller, "document.body.dataset.tState === 'ready' && !!document.querySelector('#machine-edge-builds .edge-label')")
        chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": EYE})

    def enter(self, language, theme="dark"):
        self.chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": f'localStorage.setItem("llamacppAdminTheme", "{theme}")'})
        self.open(language, "&host=hotel")
        # A press that began on a page drawn anew meanwhile is no click: a person presses again.
        for _ in range(5):
            self.press("eye.one('#machine-edge-builds .edge-label')")
            self.read("eye.still()")
            if self.read("!!eye.one('#machine-edge-builds[data-open=pinned]')"):
                break
        self.wait(self.READ)
        self.aside()
        self.read("eye.still()")
        return self

    def read(self, script):
        return self.chrome.eval(script)

    def mouse(self, x, y, kind="mouseMoved", held=False):
        self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "none" if kind == "mouseMoved" and not held else "left", "buttons": int(held),
                                                      "clickCount": int(kind != "mouseMoved")})

    def middle(self, what):
        return self.read(f"(() => {{ const el = {what}; el.scrollIntoView({{ block: 'nearest' }}); const r = eye.box(el); return [(r.left + r.right) / 2, (r.top + r.bottom) / 2]; }})()")

    def over(self, what):
        self.mouse(*self.middle(what))

    def on_strip(self, group, hours, down=.5):
        """The mouse on a strip, so many hours ago."""
        r = self.read(f"(() => {{ const bar = eye.bar('{group}'); bar.scrollIntoView({{ block: 'nearest' }}); return eye.box(bar); }})()")
        self.mouse(r["left"] + r["wide"] * (1 - hours * HOUR / DAY), r["top"] + r["high"] * down)

    def aside(self):
        """Off the drawer: the first point of the window's top is over nothing of it."""
        self.mouse(3, 3)

    def press(self, what):
        x, y = self.middle(what)
        self.mouse(x, y)
        self.mouse(x, y, "mousePressed", held=True)
        self.mouse(x, y, "mouseReleased")

    def key(self, key, code):
        self.chrome.call("Input.dispatchKeyEvent", {"type": "keyDown", "key": key, "code": key, "windowsVirtualKeyCode": code})
        self.chrome.call("Input.dispatchKeyEvent", {"type": "keyUp", "key": key, "code": key, "windowsVirtualKeyCode": code})

    def picture(self):
        return self.chrome.call("Page.captureScreenshot")["data"]

    def asked(self, path):
        return sum(1 for _, _, one in self.controller.asked if one == path)


class Cases:
    def __init__(self, chrome, shots=None):
        self.chrome, self.shots, self.problems = chrome, shots, []

    def expect(self, what, got, want=True):
        if got != want:
            self.problems.append(f"{what}: {got!r}, expected {want!r}")

    def person(self, world, window=(1432, 900), language="ru", theme="dark"):
        person = Person(self.chrome, world)
        person.window(*window)
        return person.enter(language, theme)

    def shoot(self, person, *said):
        """The page as it stands, for a person to look at: `--shots`."""
        if self.shots:
            self.shots.mkdir(parents=True, exist_ok=True)
            (self.shots / f"{'-'.join(map(str, said)).replace(' ', '-')}.png").write_bytes(base64.b64decode(person.picture()))


class EyeCases(Cases):
    """What lies where, in every window and language, and what an eye tells apart."""

    WINDOWS = ((340, 800), (660, 900), (930, 900), (1432, 900))
    THEMES = ("dark", "llm")

    def run(self):
        # The longest words the strip has: a count of three figures and a silence among the runs, and a record that began within the day.
        for language in LANGUAGES:
            person = self.person(Hotel(crowd=120), language=language)
            for window in self.WINDOWS:
                self.through(person, window)
                where = f"{window[0]} px, {language}"
                self.lies(where, person)
                self.shoot(person, "eye", window[0], language)
                self.names_a_run(where, person)
            self.first_day(language)
            self.years_ago(language)
        for theme in self.THEMES:
            self.told_apart(theme)
        return self.problems

    @staticmethod
    def through(person, window):
        """The same page through another window."""
        person.window(*window)
        person.read("eye.still()")

    def lies(self, where, person):
        self.expect(f"{where}: the drawer stands open", person.read("!!eye.one('#machine-edge-builds[data-open=pinned]')"))
        strips, rows = person.read("eye.strips()"), person.read("eye.rows()")
        self.expect(f"{where}: a strip under each group", [strip["id"] for strip in strips], ["g0", "g1"])
        for strip in strips:
            name = f"{where}, strip {strip['id']}"
            self.expect(f"{name}: what is not seen whole", strip["torn"], [])
            odd = [mark for mark in strip["marks"] if mark["right"] - mark["left"] < .99 or mark["left"] < -.01 or mark["right"] > strip["wide"] + 1.01
                   or mark["top"] < -.01 or mark["bottom"] > strip["high"] + .01]
            self.expect(f"{name}: marks thinner than a point or out of it", odd, [])
        two = {mark["of"]: mark for mark in strips[0]["marks"] if mark["of"]}
        self.expect(f"{where}: two at once share the height", [two["xray"]["bottom"] <= two["yankee"]["top"] + .01, round(two["yankee"]["bottom"] - two["xray"]["top"]) == round(strips[0]["high"])], [True, True])
        times = [row for row in rows if row["when"]]
        self.expect(f"{where}: the rows that say a time", sorted(row["id"] for row in times), ["sierra", "tango", "uniform", "whiskey", "xray", "yankee"])
        for row in times:
            name = f"{where}, row {row['id']} «{row['when']}»"
            self.expect(f"{name}: seen whole", row["torn"], "")
            self.expect(f"{name}: a line begins with a point, or the time stands on the figure", [row["pointed"], row["over"] > 0], [False, False])
        self.expect(f"{where}: out of the drawer", person.read("eye.out()"), [])

    def names_a_run(self, where, person):
        """The words of a run of the longest name: the hours stand whole, and only the name may be cut."""
        person.on_strip("g1", 7.4)
        said = person.read("eye.parts(eye.one('.run-line', eye.strip('g1')))")
        self.expect(f"{where}: the words of a run are its name and its hours", [part[0] for part in said], ["time", "bdi", "span", "span"])
        self.expect(f"{where}: of them is cut", [part for part in said if part[2] and part[0] != "bdi"], [])
        person.aside()

    def first_day(self, language):
        """The first day of the record: hatched before it began, and its words say since when."""
        person = self.person(Hotel(since=6 * HOUR), language=language)
        for window in (self.WINDOWS[0], self.WINDOWS[-1]):
            self.through(person, window)
            strip = person.read("eye.strips()")[1]
            self.expect(f"{window[0]} px, {language}: what of the first day's words is not whole", strip["torn"], [])
            self.expect(f"{window[0]} px, {language}: it begins hatched", [strip["marks"][0]["gap"], round(strip["marks"][0]["left"])], ["before", 0])
            self.shoot(person, "first-day", window[0], language)

    def years_ago(self, language):
        """The longest times there are, of another year, in the narrowest window: they may take two lines, and nothing of them is cut."""
        person = self.person(Hotel(ahead=400 * DAY), self.WINDOWS[0], language)
        times = [row for row in person.read("eye.rows()") if row["when"]]
        self.expect(f"{language}: a time of another year is cut", [[row["id"], row["when"], row["torn"]] for row in times if row["torn"].startswith("cut")], [])
        self.shoot(person, "another-year", language)

    @staticmethod
    def light(colour):
        parts = [x / 255 for x in colour]
        return sum(weight * (x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4) for weight, x in zip((.2126, .7152, .0722), parts))

    @classmethod
    def contrast(cls, one, two):
        low, high = sorted((cls.light(one), cls.light(two)))
        return (high + .05) / (low + .05)

    def told_apart(self, theme):
        """The four looks of a strip on the screen's own pixels: WCAG asks 3 of a mark that carries a meaning."""
        person = self.person(Hotel(), theme=theme)
        self.expect(f"{theme}: the page is drawn in it", person.read("document.documentElement.dataset.theme"), theme)
        r = person.read("eye.box(eye.bar('g1'))")

        def under(from_hours, to_hours):
            at = [r["left"] + r["wide"] * (1 - hours * HOUR / DAY) for hours in (from_hours, to_hours)]
            box = {"left": at[0] + 3, "right": at[1] - 3, "top": r["top"] + 2, "bottom": r["bottom"] - 2}
            return person.read(f"eye.colours({json.dumps(person.picture())}, {json.dumps(box)})")
        empty, over, live, hatched = under(19.8, 18.2), under(23, 21.5), under(4, 0), under(18, 17.2)
        self.shoot(person, "theme", theme)
        self.expect(f"{theme}: an empty place, a run that is over and one that goes on are of one colour each", [len(empty), len(over), len(live)], [1, 1, 1])
        seen = {"a run that is over": self.contrast(over[0], empty[0]), "one that goes on": self.contrast(live[0], empty[0]),
                "the hatching": max(self.contrast(colour, empty[0]) for colour in hatched[:3])}
        self.expect(f"{theme}: hatched is of more colours than one", len(hatched) > 1)
        faint = {what: round(got, 2) for what, got in seen.items() if got < (1.5 if what == "the hatching" else 3)}
        self.expect(f"{theme}: too faint on an empty place", faint, {})
        apart = sum(abs(a - b) for a, b in zip(over[0], live[0]))
        self.expect(f"{theme}: a run that is over is not of the colour of one that goes on ({over[0]}, {live[0]})", apart > 60)


class HandCases(Cases):
    """One person's way through the drawer."""

    def run(self):
        for case in (self.mouse, self.keys, self.two_minutes, self.folds, self.asks, self.falls_silent, self.drag, self.mirrored):
            try:
                case()
            except Exception as err:  # noqa: BLE001 — one case that broke does not hide the others
                self.problems.append(f"{case.__name__}: {type(err).__name__}: {err}")
        return self.problems

    def mouse(self):
        person = self.person(Hotel())
        day = person.read("eye.words('g1')")
        person.on_strip("g1", 12)
        self.expect("the mouse on a run says it", [person.read("eye.words('g1')").split(" · ")[0], person.read("eye.words('g1')").split(" · ")[-1]], ["Sierra-9B", "6\u00a0ч"])
        self.expect("… and lights every run of its assembly", person.read("eye.lit('g1')"), ["sierra", "sierra"])
        self.expect("… and none of the other strip", person.read("eye.lit('g0')"), [])
        self.shoot(person, "hand", "mouse on a run")
        person.on_strip("g1", 17.6)
        self.expect("the mouse on a silence lights it", person.read("eye.lit('g1')"), ["machine"])
        person.on_strip("g0", 10, down=.8)
        self.expect("of two at once the one under the mouse", person.read("eye.lit('g0')"), ["yankee"])
        person.over("eye.row('sierra')")
        self.expect("the mouse on a row: all its runs and their sum", [person.read("eye.lit('g1')"), person.read("eye.words('g1')")], [["sierra", "sierra"], "Sierra-9B · 2 запуска · 10\u00a0ч 3\u00a0мин"])
        self.shoot(person, "hand", "mouse on a row")
        person.over("eye.row('victor')")
        self.expect("a row of one that never worked lights nothing", [person.read("eye.lit('g1')"), person.read("eye.words('g1')")], [[], day])
        person.aside()
        self.expect("the mouse away: the day's sum is back", [person.read("eye.lit('g1')"), person.read("eye.words('g1')")], [[], day])

    def on_the_strip(self, person):
        return person.read("document.activeElement?.dataset.t === 'run-strip' && document.activeElement.dataset.tId")

    def keys(self):
        world = Hotel()
        person = self.person(world)
        person.read("eye.one('summary, button', eye.one('[data-t=on-demand-list-menu]', eye.head('g1')) ?? eye.head('g1')).focus()")
        for _ in range(6):
            person.key("Tab", 9)
            if self.on_the_strip(person):
                break
        self.expect("Tab comes to the strip from the head over it", self.on_the_strip(person), "g1")
        self.expect("… to its latest mark", person.read("eye.words('g1')").split(" · ")[0], "Sierra-9B")
        walked = []
        for _ in range(3):
            person.key("ArrowLeft", 37)
            walked.append(person.read("eye.words('g1')").split(" · ")[0])
        self.expect("the arrow walks the runs back", walked, ["Tango-4B-Instruct-Vision-Thinking", "Whiskey-7B-Instruct-Vision", "Sierra-9B"])
        person.key("Home", 36)
        self.expect("Home: the first of the day", person.read("eye.words('g1')").split(" · ")[0], "Oscar-2B")
        self.shoot(person, "hand", "keys")
        person.key("ArrowRight", 39)
        said = person.read("eye.strips()[1]")
        self.expect("the arrow walks on, and a reader of the screen hears the same words", [said["words"].split(" · ")[0], said["say"]], ["Papa-3B-Instruct", said["words"]])
        kept = person.read("(window.kept = document.activeElement, eye.strips()[1].words)")
        world.start("victor")
        person.wait("eye.row('victor').closest('.build-line').dataset.buildPhase === 'running'")
        self.expect("a start on another machine's report leaves the keyboard on the strip and its words", [self.on_the_strip(person), person.read("eye.words('g1')")], ["g1", kept])
        person.key("End", 35)
        self.expect("End: the latest", person.read("eye.words('g1')").split(" · ")[0], "Victor-1B")
        person.key("Tab", 9)
        self.expect("the keyboard gone: the day's sum is back", person.read("eye.lit('g1')"), [])

    def two_minutes(self):
        world = Hotel()
        person = self.person(world)
        person.press("eye.one('[data-t=on-demand-list-menu] :is(summary, button), [data-t=on-demand-list-menu]:is(summary, button)', eye.head('g1'))")
        person.wait("eye.one('[data-t=on-demand-list-figures]', eye.head('g1')).checkVisibility()")
        was = person.read("""(window.held = { head: eye.head('g1'), strip: eye.strip('g1'), bar: eye.bar('g1'), row: eye.row('sierra'), menu: eye.one('[data-t=on-demand-list-menu]', eye.head('g1')),
          focus: document.activeElement }, { when: eye.rows().find((row) => row.id === 'sierra').when, left: eye.one('.run-line time', eye.strip('g1')).textContent })""")
        beats = person.asked("/api/on-demand/groups")
        for _ in range(12):
            world.ahead += 11
            time.sleep(1)
        now = person.read("""({ when: eye.rows().find((row) => row.id === 'sierra').when, left: eye.one('.run-line time', eye.strip('g1')).textContent,
          same: [held.head === eye.head('g1'), held.strip === eye.strip('g1'), held.bar === eye.bar('g1'), held.row === eye.row('sierra'), held.menu.isConnected, held.focus === document.activeElement],
          open: eye.one('[data-t=on-demand-list-figures]', eye.head('g1')).checkVisibility() })""")
        self.shoot(person, "hand", "menu after two minutes")
        self.expect("two minutes with the menu open: the head, the strip, its bar, the row, the menu and the keyboard's place are the same elements", now["same"], [True] * 6)
        self.expect("… the menu is open", now["open"])
        self.expect("… the page read the groups meanwhile", person.asked("/api/on-demand/groups") - beats >= 2)
        grown = [int(said["when"].partition("\u00a0ч ")[2].split()[0]) for said in (was, now)]
        self.expect(f"… and the time has grown by two minutes ({was['when']} → {now['when']})", grown[1] - grown[0] in (2, 3))
        self.expect("… the day's beginning with it", was["left"] != now["left"])

    def folds(self):
        person = self.person(Hotel())
        rows = len(person.read("eye.ids()"))
        person.on_strip("g1", 12)
        x, y = person.middle("eye.bar('g1')")
        person.mouse(x, y, "mousePressed", held=True)
        person.mouse(x, y, "mouseReleased")
        self.expect("a press on the strip folds nothing", len(person.read("eye.ids()")), rows)
        person.press("eye.one('[data-build-fold=g1]')")
        person.aside()
        self.expect("a folded group shows no row of its own", person.read("eye.ids().filter((id) => ['sierra', 'tango', 'whiskey', 'uniform', 'victor'].includes(id))"), [])
        self.expect("… and keeps its strip", person.read("[eye.strip('g1').checkVisibility(), eye.strips()[1].marks.length > 6]"), [True, True])
        self.shoot(person, "hand", "folded")

    def asks(self):
        world = Hotel()
        person = Person(self.chrome, world)
        person.window(1432, 900)
        person.open("ru", "&host=hotel")
        time.sleep(3)
        self.expect("the drawer shut: nobody asks for the day", person.asked("/api/machine-runs"), 0)
        person.press("eye.one('#machine-edge-builds .edge-label')")
        person.wait(Person.READ)
        time.sleep(4)
        self.expect("the drawer open: the day is asked once", person.asked("/api/machine-runs"), 1)
        world.stop("sierra")
        person.wait("eye.row('sierra').closest('.build-line').dataset.buildPhase === 'stopped' && !eye.all('.run-bar i.is-live', eye.strip('g1')).length")
        time.sleep(3)
        self.expect("a run that ended: once more", person.asked("/api/machine-runs"), 2)
        self.expect("… its row is the first of the ones that stand, with the hours of its run", [person.read("eye.ids().filter((id) => ['sierra', 'tango', 'whiskey', 'uniform', 'victor'].includes(id))"),
                                                                                                "–" in person.read("eye.rows().find((row) => row.id === 'sierra').when")],
                    [["sierra", "tango", "whiskey", "uniform", "victor"], True])

    def falls_silent(self):
        world = Hotel()
        person = self.person(world)
        order = person.read("eye.ids()")
        world.silent(20 * MINUTE)
        person.wait("eye.all('[data-run-gap=mute]').length === 2")
        strip = person.read("eye.strips()[1]")
        mute = next(mark for mark in strip["marks"] if mark["gap"] == "mute")
        self.expect("hatched from the last report to now", [round(mute["left"] / strip["wide"], 2), round(mute["right"]) >= round(strip["wide"]) - 1], [round(1 - 20 / 1440, 2), True])
        self.expect("the words under it say how long nobody knows of", strip["words"], "7 запусков, 1\u00a0ч 8\u00a0мин без данных")
        self.expect("no segment is of a model that works: nobody knows", person.read("eye.all('.run-bar i.is-live').length"), 0)
        person.wait("eye.row('sierra').closest('.build-line').dataset.buildPhase === 'unknown'")   # the groups say it a beat later
        self.expect("no row changed its place", person.read("eye.ids()"), order)
        self.expect("no row says since when it works", [row["when"] for row in person.read("eye.rows()") if row["id"] in ("sierra", "xray")], ["", ""])
        self.shoot(person, "hand", "silent")

    def drag(self):
        person = self.person(Hotel())
        x, y = person.middle("eye.row('oscar')")
        person.mouse(x, y)
        person.mouse(x, y, "mousePressed", held=True)
        to = person.read("(() => { const r = eye.box(eye.row('tango')); return [(r.left + r.right) / 2, (r.top + r.bottom) / 2]; })()")
        for step in range(1, 9):
            person.mouse(x + (to[0] - x) * step / 8, y + (to[1] - y) * step / 8, held=True)
        person.wait("eye.one('[data-od-drop]', eye.head('g1'))")
        head, strip = person.read("[eye.box(eye.head('g1')), eye.box(eye.strip('g1'))]")
        height = person.read("parseFloat(eye.one('[data-od-drop]', eye.head('g1')).style.getPropertyValue('--target-height'))")
        last = person.read("Math.max(...['sierra', 'tango', 'whiskey', 'uniform', 'victor'].map((id) => eye.box(eye.row(id)).bottom))")
        self.shoot(person, "hand", "drag")
        self.expect("the frame of a drag goes from over the strip to under the last row", [head["top"] <= strip["top"], head["top"] + height >= last - 1], [True, True])
        person.key("Escape", 27)
        person.mouse(to[0], to[1], "mouseReleased")

    def mirrored(self):
        person = self.person(Hotel())
        before = person.read("eye.strips()[1]")
        person.read("document.documentElement.setAttribute('dir', 'rtl'); eye.still()")
        after = person.read("eye.strips()[1]")
        off = [mark["of"] or mark["gap"] for mark, other in zip(before["marks"], after["marks"]) if abs(mark["left"] - (after["wide"] - other["right"])) > 1.5]
        self.expect("in a document read from the right every mark lies as in a mirror", [len(after["marks"]) == len(before["marks"]), off], [True, []])
        self.shoot(person, "hand", "mirrored")


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", choices=("eye", "hand"))
    asked.add_argument("--shots", type=Path)
    said = asked.parse_args()
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    problems = []
    for name, cases in {"eye": EyeCases, "hand": HandCases}.items():
        if said.only in (None, name):
            chrome = Chrome(binary)
            try:
                problems += cases(chrome, said.shots).run()
            finally:
                chrome.close()
    print("\n".join(f"  - {one}" for one in problems))
    print(f"The strip of a day in Chrome FAILED ({len(problems)})" if problems else "The strip of a day in Chrome OK: seen and pressed in four windows and six languages")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
