#!/usr/bin/env python3
"""The emoji of the winners in the drawer of a machine's builds, and the window with the places of a build over them, in a real Chrome (#792).

What is asked and when, what stands in a row and what is in the window is held by value in node (test_js_build_emoji.py). Where all that stands, and what a real mouse, the
keys and a finger do, only a browser knows. So the machine's page is opened in a real headless Chrome: index.html with its modules and stylesheets from this tree, over what a
made-up controller answers (`Town`), and the page's own beat reads it.

`--only eye`: the drawer 465, 418, 340 and 300 px wide, in a high window and in two low ones, in six languages, and in both themes.
`--only hand`: one person's way through it with the mouse, the keys and a finger. The two may run at once. `--shots DIR` keeps the pictures of the eye.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. AGENTS.md says when to run it.

Run: python3 scripts/test_js_build_emoji_chrome.py [--only eye|hand] [--shots DIR] 3</dev/null 4</dev/null
"""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _page_in_chrome import LANGUAGES  # noqa: E402
from _winners import Winners  # noqa: E402
from test_js_build_focus import Chrome  # noqa: E402
from test_js_run_strip_chrome import HOUR, MINUTE, Cases, Hotel, Person  # noqa: E402

GIB = 1024


class Town(Hotel):
    """The machine of the accepted picture: eleven builds of one group, the first of them at work, and two of no group."""

    #: An assembly's id → its model, author, quant, card and MiB on it.
    BUILDS = {"c-aspen": ("Aspen-35B-A3B-Basalt", "author-a", "NVFP4", 1, 42189), "c-birch": ("Birch-Coder-V1-40B-Loop-Instruct-AWQ-4bit", "author-b", "AWQ", 1, 28 * GIB),
              "c-cedar": ("Cedar-2-Mini-Basalt", "author-a", "NVFP4", 1, 22.5 * GIB), "c-dogwood": ("Dogwood-1.5-30B-GGUF", "author-c", "UD-Q5_K_XL", 1, 25.7 * GIB),
              "c-elm": ("Elm-d24-loop-research-GGUF", "author-d", "IQ4_NL", 1, 18.1 * GIB), "c-fir": ("Fir-Flash-Next-Basalt", "author-a", "UD-IQ3_XXS", 1, 48.3 * GIB),
              "c-ginkgo": ("Ginkgo-5-Nano-Basalt", "author-a", "MXFP4", 1, 36.6 * GIB), "c-hazel": ("Hazel-4-Flash-GGUF", "author-c", "Q4_K_M", 1, 21.9 * GIB),
              "c-iris": ("Iris-4-flash-Basalt", "author-a", "NVFP4", 1, 44 * GIB), "c-juniper": ("Juniper-1-40B-GGUF", "author-e", "Q4_K_M", 1, 29.4 * GIB),
              "c-kapok": ("Kapok-27B-NInfer", "author-f", "default", 1, 17.8 * GIB), "c-larch": ("Larch-8B-GGUF", "author-c", "Q8_0", 0, 9 * GIB), "c-maple": ("Maple-4B-GGUF", "author-e", "Q8_0", 0, 5 * GIB)}
    GROUPS = {"g1": (1, tuple(BUILDS)[:11])}
    CARDS = {0: ("NVIDIA GeForce RTX 4090", 24576), 1: ("NVIDIA RTX PRO 5500", 61440)}

    def __init__(self, on="c-aspen"):
        self.ahead, self.born, self.revision, self.quiet, self.gaps = 0, time.time(), 1, None, []
        self.since = self.born - 90 * HOUR
        self.places = Winners().places()
        # A person's own category, won by a build of no group: its author and its time are one text there.
        self.places["nominations"].append(dict(id="mine", name="Sewing", emoji="🪡", own=True, compared=2))
        self.places["builds"]["c-larch"] = [dict(nomination="mine", place=1, passes=3, builtIn=False, solved=4, asked=5)]
        self.runs = [self.run(on, 6 * HOUR + 52 * MINUTE, None)] + [self.run(cell, 8 * HOUR + n * HOUR, 7 * HOUR + n * HOUR + 3 * MINUTE) for n, cell in enumerate(self.BUILDS) if cell != on]

    def server(self, cell):
        return super().server(cell) | dict(modelSizeBytes=round(self.BUILDS[cell][4] * 2 ** 20))

    @property
    def said(self):
        return super().said | {"/api/nominations/places": lambda _: self.places}


class Visitor(Person):
    """A person before the drawer of the town, with a mouse, the keys and a finger."""

    READ = "document.querySelectorAll('.machine-builds .build-emoji[data-fit]').length === 5"
    PLACES = "/api/nominations/places"

    #: What the test reads off the page beside the `eye` of the strips.
    EYES = r"""
Object.assign(eye, {
  winners: (cell) => eye.one(".build-emoji", eye.row(cell)),
  mark: (cell, at = 0) => eye.all(".nm-mark", eye.winners(cell))[at],
  tip: () => eye.one(".build-emoji-tip"),
  // The window over the emoji: whose it is, its lines, and the one that stands out.
  said: () => { const tip = eye.tip(); return tip && { of: tip.dataset.tId, lines: eye.all("tbody tr", tip).length, on: eye.one(".is-on", tip)?.cells[2].textContent ?? "", name: eye.one("b", tip).textContent }; },
  // The boxes of what an element shows: its words where they are cut off, no farther than it goes itself.
  ink(el) {
    const words = document.createRange(); words.selectNodeContents(el);
    const own = eye.box(el), cut = getComputedStyle(el).overflowX !== "visible";
    return [...words.getClientRects()].filter((r) => r.width).map((r) => ({ left: r.left, top: r.top, bottom: r.bottom, right: cut ? Math.min(r.right, own.right) : r.right }));
  },
  touch: (a, b) => a.left < b.right - .5 && b.left < a.right - .5 && a.top < b.bottom - .5 && b.top < a.bottom - .5,
  // The rows with emoji: how many of them are seen, the number of the others, and what is wrong with where they stand.
  emoji: () => eye.all(".machine-builds .build-emoji").filter((el) => el.checkVisibility()).map((el) => {
    const pick = el.closest(".build-pick"), row = eye.box(pick), seen = [...el.children].filter((one) => one.getClientRects().length), marks = seen.map(eye.box);
    const words = { name: eye.all(".build-first > *", pick), when: eye.all(".build-who, .build-when time, .build-meta:not(:has(> span))", pick), size: eye.all(".ui-legend-figure", pick) };
    const over = Object.entries(words).filter(([, all]) => all.flatMap(eye.ink).some((ink) => marks.some((mark) => eye.touch(ink, mark)))).map(([what]) => "over the " + what);
    const out = marks.some((mark) => mark.left < row.left - .5 || mark.right > row.right + .5 || mark.top < row.top - .5 || mark.bottom > row.bottom + .5) ? ["out of its row"] : [];
    const lines = new Set(marks.map((mark) => Math.round(mark.top))).size > 1 ? ["on more lines than one"] : [];
    const more = seen.at(-1).matches(".build-emoji-more") ? Number(seen.at(-1).textContent) : 0, all = Number(el.dataset.rest) + el.children.length - 1;
    return { id: el.dataset.tId, seen: seen.length - (more ? 1 : 0), more, wrong: [...over, ...out, ...lines, ...(seen.length - (more ? 1 : 0) + more === all ? [] : ["the number of the others"])] };
  }),
  // The rows with a number where one emoji more would have had its room too: with the number of the others then, 7 px off the words of the row.
  roomy: () => eye.all(".machine-builds .build-emoji").filter((el) => {
    const next = [...el.children].slice(0, -1).find((one) => one.hidden), more = el.lastElementChild, text = more.textContent;
    if (!next || !el.checkVisibility()) return false;
    const others = Number(text) - 1;
    next.hidden = false; more.textContent = "+" + others; more.hidden = !others;
    const own = eye.box(el), words = eye.all(".build-first > *, .build-who, .build-when time, .build-meta:not(:has(> span))", el.closest(".build-pick")).flatMap(eye.ink);
    const ends = words.filter((ink) => ink.bottom > own.top + 1 && ink.top < own.bottom - 1).map((ink) => ink.right);
    next.hidden = true; more.textContent = text; more.hidden = false;
    return own.left - Math.max(...ends) > 7.1;
  }).map((el) => el.dataset.tId),
  // How high the rows are, as they stand and as they would without the emoji.
  heights() {
    const rows = eye.all(".machine-builds .build-pick"), all = eye.all(".machine-builds .build-emoji"), high = () => rows.map((el) => Math.round(eye.box(el).high * 10) / 10);
    const now = high(), homes = all.map((el) => el.parentElement);
    all.forEach((el) => el.remove());
    const bare = high();
    all.forEach((el, i) => homes[i].append(el));
    return [now, bare];
  },
  // Where the window over the emoji of `cell` stands: whole in the window of the browser, no wider than the drawer, off the emoji, and with nothing cut in it.
  tipStands(cell) {
    const tip = eye.box(eye.tip()), at = eye.box(eye.winners(cell)), drawer = eye.box(eye.drawer()), wrong = [];
    if (tip.top < 0 || tip.bottom > innerHeight || tip.left < 0 || tip.right > innerWidth) wrong.push("out of the window");
    if (tip.left < drawer.left - .5 || tip.right > drawer.right + .5) wrong.push("out of the drawer");
    if (eye.touch(tip, at) && Math.max(at.top, innerHeight - at.bottom) > tip.high + 16) wrong.push("over the emoji");
    if (eye.tip().scrollWidth > eye.tip().clientWidth || eye.tip().scrollHeight > eye.tip().clientHeight) wrong.push("cut");
    const cells = eye.all("td, th", eye.tip()).filter((el) => el.checkVisibility()), torn = cells.filter((el) => el.scrollWidth > el.clientWidth + 1 || (el.cellIndex > 2 && eye.whole(el)));
    if (torn.length) wrong.push("torn: " + torn.map((el) => el.textContent).join(", "));
    return { wrong, columns: eye.all("thead th", eye.tip()).filter((el) => el.checkVisibility()).length, side: tip.top > at.top ? "under" : "over" };
  },
  // Everything that comes to the window over the emoji from now on: whether it is taken off the page, and what becomes of its build.
  watch() { eye.seen = []; eye.watcher?.disconnect(); eye.watcher = new MutationObserver((all) => all.forEach((one) => { for (const el of one.removedNodes) if (el.classList?.contains("build-emoji-tip")) eye.seen.push("gone");
    for (const el of one.addedNodes) if (el.classList?.contains("build-emoji-tip")) eye.seen.push("came"); })); eye.watcher.observe(document.body, { childList: true }); },
  list: () => eye.one("[data-machine-legend]"),
  // The build whose emoji the mouse stands on, as the browser itself finds it.
  under: () => eye.all(".machine-builds .build-emoji").find((el) => el.matches(":hover"))?.dataset.tId ?? null,
  chosen: () => eye.one(".machine-builds .build-pick[aria-pressed=true]")?.dataset.machinePick ?? "",
  // The list as the page writes it anew: the row of `cell` alone, as after a change in it, and the whole drawer.
  draw: async (cell) => { eye.row(cell).closest(".ui-legend-item").dataset.buildSearch = ""; const { patchMachinePage } = await import("/js/topology-render.js"); patchMachinePage(); await eye.still(); },
  redraw: async () => { const { renderTopology } = await import("/js/topology-render.js"); renderTopology(); await eye.still(); },
});
"""

    def __init__(self, chrome, world):
        super().__init__(chrome, world)
        chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": self.EYES})

    def point(self, cell, at=0):
        """The mouse on an emoji of a build."""
        self.over(f"eye.mark('{cell}', {at})")

    def tip(self):
        return self.read("eye.said()")

    def tap(self, what):
        x, y = self.middle(what)
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
        self.read("eye.still()")

    def again(self):
        """What the controller says of the places now is read at once and not in a minute."""
        self.read("import('/js/build-emoji.js').then((all) => all.BUILD_EMOJI.read()).then(eye.still)")


class Drawers(Cases):
    def person(self, world, window=(1432, 1040), language="ru", theme="dark"):
        person = Visitor(self.chrome, world)
        person.window(*window)
        return person.enter(language, theme)


class EyeCases(Drawers):
    """Where the emoji and the window over them stand."""

    #: The drawer is 465 px wide and no wider than the window less 42: these are the four widths of the acceptance, and the last three windows are low.
    WINDOWS = ((507, 900), (460, 900), (382, 900), (342, 900), (1432, 690), (1432, 520), (342, 520))
    WIDE = {507: 465, 460: 418, 382: 340, 342: 300, 1432: 465}

    def __init__(self, chrome, shots=None, languages=LANGUAGES):
        super().__init__(chrome, shots)
        self.languages = languages

    def run(self):
        for language in self.languages:
            # Dogwood is first in six and works: its time is the longest there is, and the room beside it the least.
            person = self.person(Town(on="c-dogwood"), language=language)
            for window in self.WINDOWS:
                person.window(*window)
                person.read("eye.still()")
                self.rows(f"{window[0]}×{window[1]}, {language}", person, window)
                self.tips(f"{window[0]}×{window[1]}, {language}", person, window)
                self.shoot(person, "eye", *window, language)
        self.themes()
        return self.problems

    def rows(self, where, person, window):
        self.expect(f"{where}: the drawer", person.read("Math.round(eye.box(eye.drawer()).wide)"), self.WIDE[window[0]])
        rows = person.read("eye.emoji()")
        self.expect(f"{where}: the rows with emoji", sorted(row["id"] for row in rows), ["c-cedar", "c-dogwood", "c-fir", "c-kapok", "c-larch"])
        self.expect(f"{where}: what is wrong with them", [row for row in rows if row["wrong"]], [])
        self.expect(f"{where}: an emoji is seen in each", [row["id"] for row in rows if not row["seen"]], [])
        self.expect(f"{where}: a number where one more would have had room", person.read("eye.roomy()"), [])
        now, bare = person.read("eye.heights()")
        self.expect(f"{where}: the height of the rows without them", bare, now)
        self.expect(f"{where}: out of the drawer", person.read("eye.out()"), [])

    def tips(self, where, person, window):
        for cell in ("c-cedar", "c-dogwood", "c-fir", "c-kapok", "c-larch"):
            person.point(cell)
            person.read("eye.still()")
            self.expect(f"{where}: the window of {cell}", (person.tip() or {}).get("of"), cell)
            stands = person.read("eye.tipStands(eye.said().of)")
            self.expect(f"{where}: how the window of {cell} stands", [stands["wrong"], stands["columns"]], [[], 4 if window[0] <= 445 else 5])
        person.aside()

    def themes(self):
        for theme in ("dark", "llm"):
            person = self.person(Town(), theme=theme)
            self.expect(f"{theme}: the page is drawn in it", person.read("document.documentElement.dataset.theme"), theme)
            person.point("c-fir", 1)
            self.shoot(person, "theme", theme)


class HandCases(Drawers):
    """One person's way through the emoji."""

    def run(self):
        for case in (self.asks, self.mouse, self.redrawn, self.chooses, self.escape, self.keys, self.finger, self.scrolls, self.carries, self.search, self.narrower):
            try:
                case()
                print(f"{case.__name__} OK" if not self.problems else f"{case.__name__}: {len(self.problems)} problems so far")
            except Exception as err:  # noqa: BLE001 — one case that broke does not hide the others
                self.problems.append(f"{case.__name__}: {type(err).__name__}: {err}")
        return self.problems

    def asks(self):
        world = Town()
        person = Visitor(self.chrome, world)
        person.window(1432, 1040)
        person.open("ru", "&host=hotel")
        time.sleep(1)
        self.expect("a shut drawer asks nothing", person.asked(person.PLACES), 0)
        person = self.person(world)
        time.sleep(6)
        self.expect("an open one asks once, however often it is drawn", person.asked(person.PLACES), 1)

    def mouse(self):
        person = self.person(Town())
        person.over("eye.row('c-fir')")
        self.expect("the mouse on a row: its hint and no window", [person.tip(), person.read("eye.row('c-fir').title !== ''")], [None, True])
        person.point("c-fir")
        self.expect("on an emoji: all the places of the build", person.tip(), dict(of="c-fir", lines=8, on="Умнее в целом", name="Fir-Flash-Next-Basalt"))
        self.expect("… and the hint of the row is silent there", person.read("eye.winners('c-fir').getAttribute('title')"), "")
        person.read("eye.watch()")
        person.point("c-fir", 3)
        self.expect("along the row its bright line moves", [person.tip()["on"], person.read("eye.seen")], ["Исследование", []])
        person.point("c-dogwood")
        self.expect("on another row: its own", [person.tip()["of"], person.tip()["on"]], ["c-dogwood", "Счёт"])
        person.point("c-larch")
        self.expect("of a build of no group, all by a loop", person.tip(), dict(of="c-larch", lines=1, on="Sewing", name="Larch-8B-GGUFloop × 3"))
        person.over("eye.one('.build-name', eye.row('c-kapok'))")
        self.expect("on a name: none", person.tip(), None)
        person.point("c-kapok")
        person.aside()
        self.expect("away from the drawer: none", person.tip(), None)

    def redrawn(self):
        """The list is drawn anew under the window: its row alone, the whole drawer, and by every beat of the page."""
        world = Town()
        person = self.person(world)
        said = dict(of="c-fir", lines=8, on="Логика", name="Fir-Flash-Next-Basalt")
        person.point("c-fir", 1)
        for way in ("draw('c-fir')", "redraw()"):
            person.read("(eye.watch(), eye.was = eye.row('c-fir'), true)")
            person.read(f"eye.{way}")
            self.expect(f"{way}: the row is another element, and the window is the same", [person.read("eye.was === eye.row('c-fir')"), person.tip(), person.read("eye.seen")], [False, said, []])
        world.BUILDS = world.BUILDS | {"c-aspen": (*world.BUILDS["c-aspen"][:4], 50 * GIB)}
        person.wait("eye.one('.ui-legend-figure', eye.row('c-aspen')).textContent.startsWith('50')")
        time.sleep(3)
        self.expect("it stands through the beats of the page, and never went", [person.tip(), person.read("eye.seen")], [said, []])
        world.places["builds"]["c-fir"][1]["solved"] = 18
        person.again()
        self.expect("it says the new numbers", [person.read("eye.one('.is-on', eye.tip()).cells[3].textContent"), person.read("eye.seen")], ["18 из 19", []])
        world.places["builds"]["c-fir"] = world.places["builds"]["c-fir"][4:]
        person.again()
        self.expect("its build is first in nothing any more: the emoji and the window are gone", [person.read("!!eye.winners('c-fir')"), person.tip()], [False, None])
        person.point("c-dogwood")
        world.start("c-hazel")
        person.wait("eye.row('c-hazel').closest('.build-line').dataset.buildPhase === 'running'")
        person.read("eye.still()")
        self.expect("the rows went down under the mouse, which stands on another now: no window speaks of a row that is not under it", (person.tip() or {}).get("of") == person.read("eye.under()"), True)

    def chooses(self):
        person = self.person(Town())
        person.press("eye.mark('c-fir')")
        person.read("eye.still()")
        self.expect("the mouse presses the row on its emoji as anywhere on it", person.read("eye.chosen()"), "c-fir")

    def escape(self):
        person = self.person(Town())
        person.point("c-fir")
        person.key("Escape", 27)
        self.expect("the first Escape shuts the window and not the drawer", [person.tip(), person.read("!!eye.one('#machine-edge-builds[data-open]')")], [None, True])
        person.read("eye.draw('c-fir')")
        self.expect("a drawing does not bring it back", person.tip(), None)
        person.key("Escape", 27)
        person.read("eye.still()")
        self.expect("the next one is of the drawer", person.read("!!eye.one('#machine-edge-builds[data-open]')"), False)

    def keys(self):
        world = Town()
        person = self.person(world)
        person.read("eye.one('.build-search input').focus()")
        for _ in range(60):
            person.key("Tab", 9)
            if person.read("document.activeElement?.dataset.machinePick === 'c-fir'"):
                break
        self.expect("the keyboard on a row opens the window, without a bright line", person.tip(), dict(of="c-fir", lines=8, on="", name="Fir-Flash-Next-Basalt"))
        self.expect("… and stands whole", person.read("eye.tipStands('c-fir').wrong"), [])
        said = person.read("eye.row('c-fir').getAttribute('aria-label')")
        self.expect("whoever hears the row is told the places", "1-е место: Умнее в целом, Логика, Бэк, Исследование. 2-е место: Счёт, Доводит до конца. 3-е место: Код, Не выдумывает" in said, True)
        for way in ("draw('c-fir')", "redraw()"):
            person.read("(eye.watch(), eye.was = eye.row('c-fir'), true)")
            person.read(f"eye.{way}")
            self.expect(f"{way}: the row is drawn anew, the keyboard and the window stay",
                        [person.read("eye.was === eye.row('c-fir')"), person.read("document.activeElement.dataset.machinePick"), (person.tip() or {}).get("of"), person.read("eye.seen")], [False, "c-fir", "c-fir", []])
        person.key("Escape", 27)
        self.expect("Escape shuts it and leaves the keyboard there", [person.tip(), person.read("document.activeElement.dataset.machinePick"), person.read("!!eye.one('#machine-edge-builds[data-open]')")], [None, "c-fir", True])
        for _ in range(12):
            person.key("Tab", 9)
            if person.read("document.activeElement?.dataset.machinePick === 'c-kapok'"):
                break
        self.expect("the next row with emoji has its own, also where the list scrolls to it", [(person.tip() or {}).get("of"), person.read("eye.tip() && eye.tipStands('c-kapok').wrong")], ["c-kapok", []])
        person.key("Enter", 13)

    def finger(self):
        person = self.person(Town(), window=(382, 900))
        before = person.read("eye.chosen()")
        person.tap("eye.mark('c-dogwood')")
        self.expect("a finger on the emoji opens the window and does not choose the build", [person.tip()["of"], person.read("eye.chosen()")], ["c-dogwood", before])
        person.tap("eye.one('.build-emoji-more', eye.winners('c-dogwood'))")
        self.expect("on the number of the others: the same without a bright line", [person.tip()["of"], person.tip()["on"]], ["c-dogwood", ""])
        person.tap("eye.one('.build-section, .machine-panel-head', eye.drawer())")
        self.expect("beside it: it is gone", [person.tip(), person.read("eye.chosen()")], [None, before])
        person.tap("eye.mark('c-dogwood')")
        person.tap("eye.one('.build-name', eye.row('c-cedar'))")
        self.expect("on a name: it is gone and the build is chosen", [person.tip(), person.read("eye.chosen()")], [None, "c-cedar"])

    def scrolls(self):
        person = self.person(Town(), window=(1432, 690))
        person.point("c-dogwood")
        self.expect("the window before a scroll", person.tip()["of"], "c-dogwood")
        x, y = person.middle("eye.mark('c-dogwood')")
        person.chrome.call("Input.dispatchMouseEvent", {"type": "mouseWheel", "x": x, "y": y, "deltaX": 0, "deltaY": 60})
        person.wait("eye.list().scrollTop > 40")
        self.expect("a scroll shuts it, or gives it to the row that came under the mouse", (person.tip() or {}).get("of") != "c-dogwood", True)

    def carries(self):
        person = self.person(Town())
        person.point("c-fir")
        x, y = person.middle("eye.mark('c-fir')")
        person.mouse(x, y, "mousePressed", held=True)
        for step in range(1, 9):
            person.mouse(x - 6 * step, y + 4 * step, held=True)
        self.expect("a row in the hand has no window", [person.read("document.documentElement.classList.contains('machine-dragging')"), person.tip()], [True, None])
        x, y = person.middle("eye.mark('c-kapok')")
        person.mouse(x, y, held=True)
        self.expect("and none comes while it is carried", person.tip(), None)
        person.key("Escape", 27)
        person.mouse(x, y, "mouseReleased")

    def search(self):
        person = self.person(Town())
        person.press("eye.one('.build-search input')")
        person.chrome.call("Input.insertText", {"text": "Kapok"})
        person.read("eye.still()")
        person.point("c-kapok")
        self.expect("a row the search left has its window", person.tip()["of"], "c-kapok")
        person.chrome.call("Input.insertText", {"text": "x"})
        person.read("eye.still()")
        self.expect("a row the search put away takes its window along", person.tip(), None)

    def narrower(self):
        """The same drawer in another window: how many emoji have room is counted anew, and once for one width."""
        person = self.person(Town(on="c-dogwood"), window=(507, 900))
        wide = person.read("eye.emoji().find((row) => row.id === 'c-dogwood')")
        person.window(342, 900)
        person.read("eye.still()")
        narrow = person.read("eye.emoji().find((row) => row.id === 'c-dogwood')")
        self.expect("fewer have room in a narrower drawer, and the others are its number", [narrow["seen"] < wide["seen"], narrow["seen"] + narrow["more"], narrow["wrong"]], [True, 6, []])
        person.window(507, 900)
        person.read("eye.still()")
        self.expect("and they come back", person.read("eye.emoji().find((row) => row.id === 'c-dogwood')"), wide)


def main():
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("--only", choices=("eye", "hand"))
    ask.add_argument("--languages", nargs="*", default=LANGUAGES)
    ask.add_argument("--shots", type=Path)
    asked = ask.parse_args()
    binary = Chrome.find()
    if not binary:
        print("SKIPPED: Chrome not found")
        return 0
    chrome, problems = Chrome(binary), []
    try:
        if asked.only != "eye":
            problems += HandCases(chrome, asked.shots).run()
        if asked.only != "hand":
            problems += EyeCases(chrome, asked.shots, asked.languages).run()
    finally:
        chrome.close()
    if problems:
        print(f"the emoji of the winners FAILED ({len(problems)}):", *problems, sep="\n  - ")
        return 1
    print("the emoji of the winners in the drawer OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
