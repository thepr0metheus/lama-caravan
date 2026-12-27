#!/usr/bin/env python3
"""The table «Engine IDs» of /engines, whose rows open, in a real Chrome, seen and pressed (issue #760, step 3; the owner's choice of 2026-12-23, «1 · Заметка под мышью»).

What a row says and what each press writes is held in node (test_js_engine_ids_table.py, test_js_engine_row.py). Here is what an eye and a hand meet, on the page
itself over the made-up caravan of those tests (_js_engine_moves.mjs), with notes as long as a person may write, one of them in Arabic.

`--only eye`: windows 340, 640, 930, 1440 and 1877 px wide, in six languages, every row of the kinds that differ opened:
  * the table is no wider than its block and the page no wider than the window; a column stands on one line from the head down, none is squeezed to nothing;
  * the head's parts, a row's buttons and each part of an opened row stand inside their place, and nothing of them on another;
  * the search field and the buttons beside it stand where they stood while a person types in it, whatever is found, with a scrollbar that takes room as without one;
  * the note of an engine under the mouse is whole in the window at any edge of it, stands off its name where there is room, and moves nothing;
  * the windows a row and the head open stand inside the screen; their buttons are in sight whatever the words above them take, and the ring round a field in the keyboard's
    hands is not cut; the mark of a choice stands beside its words; each sentence is read the way its language is; in both themes words stand out by 4.5 to 1.
`--only hand`: one person's way, by the keys, by the mouse and with a finger:
  * Tab comes to a row's arrow, and the note stands beside it; Esc puts the note away, Enter opens the row, and the rows over it stand;
  * a question asked before a write is not answered by the key that asked it, and keeps the keyboard till it is answered;
  * a key held down opens a row's window once and shuts it once (#787: a browser gives the keyboard to the window's ✕, and Enter held shut it and opened it again), and goes on
    erasing in a window that draws its field anew on every letter;
  * a window gives the keyboard back to the button that opened it; a button drawn shut gets it back once it is open again; the button of a version that went
    leaves it to the arrow of its row;
  * the page is drawn anew under the hand — the words in the search, the caret, the opened row and a press half done on Ollama's switch outlive it;
  * a row is dragged by its grip past an opened one; the address `?engine=` opens a row and brings it in sight; a finger opens a row and gets no note over it.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_engine_rows_chrome.py [--only eye|hand] [--shots DIR]
"""
import contextlib
import json
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from _page_in_chrome import LANGUAGES  # noqa: E402
from test_js_engine_moves_chrome import Walk, main  # noqa: E402

#: As long as a note may be, in paragraphs; and an Arabic one.
LONG = "\n".join(["What it is for, said at length by somebody who had the time to write it down and wanted the next person to know. " * 2, "The second paragraph names the machines, the cards and the settings that were tried. " * 5,
                  "And a word with no place to break it: " + "gale-07_a-name-as-long-as-people-give-them_" * 4])[:1000]
ARABIC = "المحرك الرئيسي لهذا اليوم، يأخذ البطاقة كلها.\nلا تشغّله مع Ollama في الوقت نفسه."
#: Every kind of row there is (ROWS, the pins' own), the engines of the strip's test whose versions are long and many, and an engine nobody added yet, with a licence
#: and terms of its models.
EVERY_ROW = """
  const all = ENGINES(), newcomer = { name: "Newcomer", facts: { added: false, license: "MIT", jobs: ["chat"], licenseModels: "the models of this family have their own terms of use, which the author of each says beside its weights" },
    versions: [version("1.4.0", [], 0)], builds: [], bare: [] };
  Object.assign(caravan, new MadeUpCaravan({ engines: { ...ROWS(), "ik-llama-cpp": all["ik-llama-cpp"], "llama-server": all["llama-server"], prism: all.prism, newcomer } }));
  Object.assign(caravan.engines["ik-llama-cpp"], { facts: { note: %s, license: "MIT", jobs: ["chat", "embedding"] } }); Object.assign(caravan.engines.prism, { facts: { note: %s, license: "MIT", jobs: ["chat"] } });
  Object.assign(caravan.engines.strata.versions[0], { source: { git: { url: "https://github.com/made-up/strata", tag: "v0.2.28" } } });
  Object.assign(caravan.engines["strata-ds"].versions[0].ids[0], { launch: { command: "{adapter}/run.sh --model {model} --host {host} --port {port}", health: "/health", adapter: { current: 2, ready: false, files: [{ name: "run.sh", size: 134 }],
    revisions: [{ rev: 2, createdAt: 1766050000, files: [{}] }, { rev: 1, createdAt: 1765900000, files: [{}] }] } } });
  Object.assign(caravan.engines.basalt.versions[1], { state: "failed", error: "the archive of the release is 12 bytes shorter than its page says" });
  caravan.engines.whisper.versions[0].ids[0].offers = 9;
  const words = ["--a-setting-with-a-long-name", "a-value-as-long-as-people-give-them", "8080"], places = { gpu: words, cpu: words };
  caravan.offered = [...Array.from({ length: 6 }, (_, at) => ({ alias: `u-${at}`, name: `Setting ${at}`, status: "ready", checked: true, source: { words, places } })),
    { alias: "u-6", name: "Context", status: "none", none: "the server of this engine takes the length from the model and has no word for it" },
    { alias: "u-7", name: "Slots", status: "exists", source: { words }, target: { words, choices: ["1", "2"] } }, { alias: "u-8", name: "Cache", status: "refused", source: { words }, refusal: "add {commands} to the launch line first" }];
""" % (json.dumps(LONG, ensure_ascii=False), json.dumps(ARABIC, ensure_ascii=False))

#: What the test reads off the page, beside what the strip's test does.
EYE = r"""
Object.assign(window.eye, {
  own: (el) => [...el.children].filter((one) => one.checkVisibility()),
  row: (number) => document.querySelector(`[data-t="engine-ids-row"][data-t-id="${number}"]`),
  // The table and its head: what stands out of its place, in words.
  table() {
    const bad = [], table = document.querySelector(".engine-ids-table"), edge = eye.box(table), columns = {};
    if (document.documentElement.scrollWidth > innerWidth) bad.push("the page is wider than the window");
    const head = document.querySelector(".engine-ids-head"); for (const part of eye.own(head)) eye.out(head, part, bad); eye.apart(eye.own(head), bad);
    eye.out(document.querySelector(".engine-ids-body"), table, bad, "the table");
    for (const line of eye.all(".engine-ids-hd, .engine-ids-line", table).filter((one) => one.checkVisibility())) {
      const r = eye.box(line), cells = eye.own(line); if (Math.abs(r.left - edge.left) > .6 || Math.abs(r.right - edge.right) > .6) bad.push(`the row «${eye.said(line)}» does not go from edge to edge of the table`);
      eye.apart(cells, bad);
      for (const cell of cells) (columns[[...line.children].indexOf(cell)] ??= new Set()).add(eye.box(cell).right.toFixed(1));
      for (const button of eye.all("button", line)) eye.out(line, button, bad);
      // What a cut word leaves in sight: a number whole, and of an engine and of a version enough to tell it by.
      for (const [part, least] of [[".eid-number", 1e4], [".engine-ids-name", 56], [".engine-ids-version code", 84]]) {
        const word = line.querySelector(part); if (!word) continue;
        const cell = word.closest('[role="cell"]'), seen = Math.min(eye.box(cell).right, eye.box(word).right) - eye.box(word).left;
        if (seen < Math.min(least, word.scrollWidth) - 1) bad.push(`of «${word.textContent}» ${Math.round(seen)} px are in sight`);
      }
    }
    for (const [at, ends] of Object.entries(columns)) if (ends.size > 1) bad.push(`column ${at} ends on ${[...ends].join(" and ")}`);
    for (const offered of eye.all(".eid-offered", table).filter((one) => one.checkVisibility())) if (offered.scrollWidth > offered.clientWidth + 1) bad.push(`«${offered.textContent}» is cut`);
    return bad;
  },
  // The rows opened: each part of them.
  opened() {
    const bad = [], held = ".engine-row-part > *, .engine-row-part > header > *, .engine-row-note > *, .engine-version > *, .engine-row-foot > *, .eid-files > *, .eid-revs > *, .eid-warn-band > *, .node-launchers button";
    for (const detail of eye.all(".engine-ids-detail")) {
      for (const part of eye.all(held, detail)) eye.out(part.closest(".engine-ids-detail"), part, bad);
      for (const home of eye.all(".engine-row-part > header, .engine-row-note, .engine-version, .engine-row-foot, .eid-files, .eid-revs, .eid-warn-band, .engine-ids-detail > div", detail)) eye.apart(eye.own(home), bad);
      // One under another they keep apart: two frames that touch read as one.
      for (const part of eye.all(".engine-row-part", detail)) eye.own(part).forEach((one, at, all) => { const gap = at && eye.box(one).top - eye.box(all[at - 1]).bottom; if (at && gap < 3.5) bad.push(`«${eye.said(one)}» stands ${gap.toFixed(1)} px under «${eye.said(all[at - 1])}»`); });
      for (const code of eye.all(".engine-version code", detail)) { const lines = Math.round(eye.box(code).height / parseFloat(getComputedStyle(code).lineHeight)); if (lines > 2) bad.push(`«${code.textContent}» is broken into ${lines} lines`); }
    }
    return bad;
  },
  // Sentences read against their language. A line of a name and a mark beside it — how a row's server answers, the foot of the row — is none.
  turned: (home, said = "p:not(:has(> :is(span, code))), h2, h3, .ui-btn, .engine-row-foot > span, .engine-version-size, .engine-version-why") => eye.all(`${home} :is(${said})`).filter((el) => /[\u0600-\u06ff\u200f]/.test(el.innerText) !== (getComputedStyle(el).direction === "rtl")).map(eye.said),
  // The answer to a write held back: `hold()`, and the next one waits for `eye.go()`.
  hold: () => { const { fetch } = window; window.fetch = async (path, asked) => { if (asked?.method === "POST") await new Promise((go) => { Object.assign(eye, { go }); }); return fetch(path, asked); }; },
  beside: () => eye.all(".engine-ids-head :is(input, .ui-btn--main, .ui-btn--plain)").map((el) => { const r = eye.box(el); return [r.left, r.top, r.width].map(Math.round).join("."); }).join(" "),
  stand: () => eye.all('[data-t="engine-ids-row"]').map((el) => Math.round(eye.box(el).top + scrollY)).join(" "),
  // The note over the page: what is wrong with where it stands. `name`: what it speaks of.
  tip(name) {
    const bad = [], el = document.querySelector(".engine-tip"), r = eye.box(el), at = eye.box(name), room = Math.max(at.top, innerHeight - at.bottom) - 18;
    if (r.left < 0 || r.top < 0 || r.right > innerWidth || r.bottom > innerHeight) bad.push(`the note goes out of the window: ${[r.left, r.top, r.right, r.bottom].map(Math.round)}`);
    if (el.scrollHeight > el.clientHeight + 1 || el.scrollWidth > el.clientWidth + 1) bad.push("the note is cut");
    if (r.height <= room && r.top < at.bottom && r.bottom > at.top) bad.push("the note stands on the name it speaks of");
    return bad;
  },
  // A window a row or the head opens.
  frame() {
    const bad = [], win = document.querySelector("dialog"), r = eye.box(win), held = "h2, header button, footer button, [data-win-body] :is(p, label, input, select, textarea)";
    if (r.left < 0 || r.top < 0 || r.right > innerWidth || r.bottom > innerHeight) bad.push("the window goes out of the screen");
    if (win.scrollWidth > win.clientWidth + 1) bad.push("the words of the window go out of it");
    if (win.scrollHeight > win.clientHeight + 1) bad.push("the window scrolls as a whole, and its buttons go out of sight");
    for (const button of eye.all("header button, footer button", win)) { const b = eye.box(button); if (!button.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2))) bad.push(`«${eye.said(button)}» is out of sight`); }
    const words = win.querySelector("[data-win-body]"), room = eye.box(words);
    if (words.scrollWidth > words.clientWidth + 1) bad.push(`what the window says is ${words.scrollWidth - words.clientWidth} px wider than it`);
    for (const field of eye.all("[data-win-body] :is(input, select, textarea, button)", win).filter((one) => one.checkVisibility())) if (eye.box(field).left - 3 < room.left || eye.box(field).right + 3 > room.right) bad.push(`the ring round «${eye.said(field) || field.dataset.t}» is cut`);
    for (const part of eye.all(held, win).filter((one) => one.checkVisibility())) if (eye.box(part).left < r.left || eye.box(part).right > r.right) bad.push(`«${eye.said(part)}» goes out of the window`);
    eye.apart(eye.all("footer button", win), bad); eye.apart(eye.all("h2, header button", win), bad);
    for (const choice of eye.all(".eid-radio", win).filter((one) => one.checkVisibility())) {
      const input = choice.querySelector("input"), mark = eye.box(input), range = document.createRange(); range.setStartAfter(input); range.setEndAfter(choice.lastChild);
      const words = eye.box(range); if (mark.right > words.left + 1 || mark.height > words.height || mark.top > words.bottom || mark.bottom < words.top) bad.push(`the mark of «${eye.said(choice)}» does not stand beside its words`);
    }
    return bad;
  },
});
"""


class Rows(Walk):
    """What the two walks over the table share: the caravan, the rows, the mouse."""

    #: The rows that differ, opened: a note and a version left half done, a version nobody needs, a launch line of its own with an adapter nobody has checked and one that
    #: is, a server beside the cells, versions many and long, a note in Arabic. The rest stay shut.
    OPENED = ("E21", "E7", "E8", "E28", "E26", "E29", "E4")
    #: The lines of the strip over this caravan.
    LINES = 2

    def visit(self, language, width=1440, height=900, opened=(), asks=""):
        """The page of this caravan, some of its rows opened."""
        person = self.person(EVERY_ROW, self.LINES)
        person.scripts.append(self.chrome.call("Page.addScriptToEvaluateOnNewDocument", {"source": EYE})["identifier"])
        person.window(width, height)
        person.open(language, asks)
        for number in opened:
            person.read(f"eye.row('{number}').querySelector('[data-t=\"engine-ids-toggle\"]').click()")
        person.wait("document.querySelectorAll('.engine-ids-detail').length >= " + str(len(opened)))
        return person

    def mouse(self, person, x, y, kind="mouseMoved", **more):
        self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "none", **more})

    def away(self, person):
        self.mouse(person, 2, 2)
        person.wait("!document.querySelector('.engine-tip')")


class Eye(Rows):
    """The table, its opened rows, the notes and the windows at the five widths in the six languages, and the look of each in both themes."""

    WINDOWS = ((1877, 1000), (1440, 900), (930, 900), (640, 800), (340, 700))
    SAYS = f"the table, its opened rows, the notes under the mouse and ten windows at {len(WINDOWS)} widths in {len(LANGUAGES)} languages and in both themes"
    #: The windows a row and the head open, by what is pressed.
    OPEN = {"edit": '[data-t="engine-row-edit"][data-t-id="E29"]', "version": '[data-t="engine-version-remove"][data-t-id="v0.2.28"]', "new": '[data-t="engine-ids-new"]',
            "name": '[data-t="engine-ids-name"][data-t-id="E21"]', "reassign": '[data-t="engine-ids-reassign"][data-t-id="E21"]', "held": '[data-t="engine-ids-delete"][data-t-id="E21"]',
            "delete": '[data-t="engine-ids-delete"][data-t-id="E28"]', "launch": '[data-t="engine-ids-launch-edit"]', "install": '[data-t="engine-ids-install"]', "offers": '[data-t="engine-ids-offers"]'}
    #: What stands in the window once its answer has come.
    READ = {"new": '[data-t="engine-id-moves"][data-t-state="read"]', "reassign": '[data-t="engine-id-moves"][data-t-state="read"]', "offers": '[data-t="engine-offers-list"]'}

    def run(self):
        for language in LANGUAGES:
            person = self.visit(language, opened=self.OPENED)
            for theme in ("dark", "llm"):
                person.read(f"document.documentElement.dataset.theme = {json.dumps(theme)}")
                self.expect(f"{language}, theme «{theme}»: what reads too weakly", person.read("eye.faint('.engine-ids')"), [])
                for name in self.OPEN:
                    self.open(person, name)
                    self.expect(f"{language}, theme «{theme}», the window «{name}»: what reads too weakly", person.read("eye.faint('dialog')"), [])
                    person.key("Escape", 27)
                self.point(person, "E21")
                self.expect(f"{language}, theme «{theme}», the note: what reads too weakly", person.read("eye.faint('.engine-tip')"), [])
                self.away(person)
            for width, height in self.WINDOWS:
                self.look(person, language, width, height)
            person.leave()
        return self.problems

    def open(self, person, name):
        press = self.OPEN[name]
        person.read(f"document.querySelector({json.dumps(press)}).scrollIntoView({{ block: 'center' }})")
        person.press(press)
        person.wait("document.querySelector('dialog')")
        if name == "new":
            person.read("(() => { const engine = document.querySelector('[data-t=\"engine-id-engine\"]'); engine.value = 'newcomer'; engine.dispatchEvent(new Event('change', { bubbles: true })); })()")
        if name in self.READ:
            person.wait(f"document.querySelector({json.dumps(self.READ[name])})")

    def point(self, person, number, block="center"):
        """The mouse on the name of row `number`, brought to an edge of the window first: at its top the row stands under the header of the page."""
        name = f"eye.row('{number}').querySelector('.engine-ids-name')"
        person.read(f"{name}.closest('{'.engine-ids-row' if block == 'start' else '.engine-ids-line'}').scrollIntoView({{ block: '{block}' }})")
        time.sleep(.05)  # the scroll puts a note away: it comes before the mouse does
        self.mouse(person, *person.read(f"(() => {{ const r = eye.box({name}); return [r.left + 8, r.top + r.height / 2]; }})()"))
        person.wait("document.querySelector('.engine-tip')")
        return f"{name}.closest('.engine-ids-face')"

    def look(self, person, language, width, height):
        person.window(width, height)
        where = f"{language}, {width} px"
        # The header of every page fits itself to a new width a frame later (header-fit.js).
        person.read("scrollTo(0, 0); new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))")
        self.expect(f"{where}, the table", person.read("eye.table()"), [])
        self.expect(f"{where}, the rows opened", person.read("eye.opened()"), [])
        self.expect(f"{where}: sentences read against their language", person.read("eye.turned('.engine-ids-table')"), [])
        self.shoot(person, "table", language, width)
        self.notes(person, where, language, width)
        for name in self.OPEN:
            self.open(person, name)
            self.expect(f"{where}, the window «{name}»", person.read("eye.frame()"), [])
            self.expect(f"{where}, the window «{name}»: sentences read against their language", person.read("eye.turned('dialog')"), [])
            self.shoot(person, name, language, width)
            person.key("Escape", 27)
            person.wait("!document.querySelector('dialog')")
        self.search(person, where)

    def notes(self, person, where, language, width):
        """The note under the mouse: a short one, one of a thousand characters and an Arabic one, at the bottom of the window and at its top."""
        stood = person.read("eye.stand()")
        for number, block in (("E21", "start"), ("E29", "end"), ("E35", "start"), ("E4", "end")):
            name = self.point(person, number, block)
            self.expect(f"{where}, the note of {number} at the «{block}» of the window", person.read(f"eye.tip({name})"), [])
            self.expect(f"{where}, the note of {number}: sentences read against their language", person.read("eye.turned('.engine-tip')"), [])
            self.expect(f"{where}, the note of {number}: the rows stand where they stood", person.read("eye.stand()"), stood)
            if number == "E29":
                self.shoot(person, "note", language, width)
            self.away(person)

    def search(self, person, where):
        person.read("scrollTo(0, 0)")
        # Where a scrollbar takes room — everywhere but on a Mac of the default settings — a page that grows short must not widen by it. A browser asked for such
        # scrollbars (CHROME, a script that starts it with `-AppleShowScrollBars Always`) measures the same below.
        self.expect(f"{where}: the scrollbar's room is kept whatever the page holds", person.read("getComputedStyle(document.documentElement).scrollbarGutter"), "stable")
        stood = person.read("eye.beside()")
        person.press(".engine-ids-find")
        for letter in "card":
            person.type(letter)
            self.expect(f"{where}: the search and the buttons beside it stand while a person types «{letter}»", person.read("eye.beside()"), stood)
        self.expect(f"{where}: the rows found by a note stand in their place", person.read("eye.table()"), [])
        person.type(" nowhere")
        person.wait("document.querySelector('[data-t=\"engine-ids-note\"][data-t-state=\"nothing\"]')")
        self.expect(f"{where}: the search and the buttons beside it stand while nothing is found", person.read("eye.beside()"), stood)
        person.read("document.querySelector('[data-t=\"engine-ids-find-clear\"]').scrollIntoView({ block: 'center' })")
        person.press('[data-t="engine-ids-find-clear"]')
        self.expect(f"{where}: «Show all» gives the field to the keyboard", person.read("[eye.at(), document.activeElement.value]"), ["engine-ids-find", ""])


class Hand(Rows):
    """One person's way through the table, by the keys, by the mouse and with a finger."""

    SAYS = "the keys, the mouse and a finger on the rows; the page drawn anew under the hand; a row dragged past an opened one; the address that opens a row"

    def run(self):
        self.keys()
        self.question()
        self.held()
        self.erased()
        self.shut()
        self.deletion()
        self.beat()
        self.drag()
        self.address()
        self.finger()
        return self.problems

    def keys(self):
        person = self.visit("ru")
        person.read("document.querySelector('.engine-moves-line:last-child [data-engine-moves-act=hide]').focus()")
        self.expect("Tab comes from the strip to the arrow of the first row", person.tab(), "engine-ids-toggle:E21")
        person.wait("document.querySelector('.engine-tip')")
        self.expect("the note of the engine stands by the keyboard too", person.read("[eye.said(document.querySelector('.engine-tip')), document.activeElement.getAttribute('aria-describedby')]"),
                    ["🪨 Basalt Main engine of the day. Takes the whole card.", "engine-tip"])
        self.shoot(person, "note-by-the-keyboard")
        person.key("Escape", 27)
        self.expect("Esc puts the note away, the keyboard stays", person.read("[!!document.querySelector('.engine-tip'), eye.at()]"), [False, "engine-ids-toggle:E21"])
        person.key("Enter", 13)
        self.expect("Enter opens the row, the keyboard stays on its arrow", person.read("[eye.row('E21').dataset.tState, eye.at()]"), ["open", "engine-ids-toggle:E21"])
        self.expect("Tab goes along the row and down what it holds", [person.tab() for _ in range(6)],
                    ["engine-ids-name:E21", "engine-ids-reassign:E21", "engine-ids-delete:E21", "engine-ids-edit:E21", "engine-row-commands", "engine-ids-toggle:E33"])
        person.tab(2, shift=True)
        person.key("Enter", 13)
        person.wait("document.querySelector('dialog')")
        person.key("Escape", 27)
        self.expect("a window shut by Esc gives the keyboard to the button that opened it", person.read("[!!document.querySelector('dialog'), eye.at()]"), [False, "engine-ids-edit:E21"])
        person.key("Enter", 13)
        person.wait("document.querySelector('dialog')")
        person.press('[data-t="engine-edit-note"]')
        person.type(" And more")
        person.press('[data-t="engine-edit-save"]')
        person.wait("!document.querySelector('dialog')")
        self.expect("a note written stands in the row, the keyboard on the button again", person.read("[eye.row('E21').querySelector('.engine-row-note').innerText.includes('And more'), eye.at()]"), [True, "engine-ids-edit:E21"])
        person.leave()

    def question(self):
        """The question a row asks before it writes, and the keys of a real browser (question-keys.js, #772)."""
        person = self.visit("ru", opened=("E25",))
        add = "engine-ids-add:E25"
        asked, sent = "!document.getElementById('confirmOverlay').hidden", "__caravan.calls.filter(([method]) => method === 'POST').map(([, path]) => path)"
        at = "document.activeElement.id || eye.at()"
        person.read("eye.row('E25').querySelector('[data-engine-ids-act=add]').focus()")
        with self.holding("Enter", 13, "\r"):
            self.expect("Enter held on the button asks once and answers nothing", person.read(f"[{asked}, {sent}, {at}]"), [True, [], "confirmDelete"])
        self.shoot(person, "question")
        self.expect("Tab goes round inside the question", [(person.tab(), person.read(at))[1] for _ in range(3)], ["confirmCancel", "confirmDelete", "confirmCancel"])
        person.key("Escape", 27)
        self.expect("Esc: nothing is written, the keyboard is on the button that asked", person.read(f"[{asked}, {sent}, {at}]"), [False, [], add])
        person.leave()

    @contextlib.contextmanager
    def holding(self, key, code, text=""):
        """A key held down as the browser tells of it: pressed, repeated six times, let go once the caller has looked. The caller looks two frames later: a question gives itself
        the keyboard in the next one."""
        said = {"key": key, "code": key, "windowsVirtualKeyCode": code}
        for repeat in (False, *[True] * 6):
            self.chrome.call("Input.dispatchKeyEvent", {"type": "keyDown", "autoRepeat": repeat, **said, **({"text": text} if text else {})})
        self.chrome.eval("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))")
        yield
        self.chrome.call("Input.dispatchKeyEvent", {"type": "keyUp", **said})

    def held(self):
        """A key held down over a window: the row's own, a `<dialog>`, whose ✕ the browser gives the keyboard to (#787)."""
        person = self.visit("ru", opened=("E21",))
        edit, stands = "engine-ids-edit:E21", "[!!document.querySelector('dialog'), windows, escapes, eye.at()]"
        person.read("""(() => { const { showModal } = HTMLDialogElement.prototype; Object.assign(window, { windows: 0, escapes: 0 });
            HTMLDialogElement.prototype.showModal = function () { window.windows++; return showModal.call(this); };
            document.addEventListener("keydown", ({ key }) => { if (key === "Escape") window.escapes++; }); document.querySelector('[data-t="engine-row-edit"][data-t-id="E21"]').focus(); })()""")
        with self.holding("Enter", 13, "\r"):
            self.expect("Enter held on «✎» opens the window once", person.read(stands), [True, 1, 0, "close"])
        with self.holding("Enter", 13, "\r"):
            self.expect("Enter held on the ✕ shuts it, and the button under it is not pressed", person.read(stands), [False, 1, 0, edit])
        person.key("Enter", 13)
        with self.holding("Escape", 27):
            self.expect("Esc held shuts the window, and the page hears it once", person.read(stands), [False, 2, 1, edit])
        person.leave()

    #: The windows that draw their body anew on every letter: what the engine's list is set to there, and the fields a person erases.
    DRAWN_ANEW = {"install": ("", ("engine-install-link",)),
                  "new": ("__custom__", ("engine-id-custom-engine", "engine-id-custom-exact", "engine-id-custom-command", "engine-id-custom-health"))}

    def erased(self):
        """Backspace held in a field that its window draws anew on every letter: it goes on erasing, as in any other field (#787)."""
        person, words = self.visit("ru"), "https://twelve"
        for window, (engine, fields) in self.DRAWN_ANEW.items():
            person.press(Eye.OPEN[window])
            person.wait("document.querySelector('dialog')")
            if engine:
                person.read(f"(() => {{ const list = document.querySelector('[data-t=\"engine-id-engine\"]'); list.value = '{engine}'; list.dispatchEvent(new Event('change', {{ bubbles: true }})); }})()")
            at = {hook: f"document.querySelector('[data-t=\"{hook}\"]')" for hook in fields}
            for field in at.values():
                person.read(f"({field}.focus(), {field}.select())")
                person.type(words)
            for hook, field in at.items():
                person.read(f"(window.first = {field}, {field}.focus(), {field}.setSelectionRange({len(words)}, {len(words)}))")
                with self.holding("Backspace", 8):
                    self.expect(f"the window «{window}», Backspace held in «{hook}»: a letter goes with every repeat", person.read(f"[{field}.value, document.activeElement === {field}]"), [words[:-7], True])
                self.expect(f"the window «{window}»: the field «{hook}» was drawn anew under the key, so this says something", person.read("first.isConnected"), False)
            person.key("Escape", 27)
            person.wait("!document.querySelector('dialog')")
        person.leave()

    def shut(self):
        """A button is shut while its write is on its way, and the browser takes the keyboard off it a moment later. A refused write leaves the button, a done one takes it."""
        person = self.visit("ru", opened=("E28",))
        path, button = "/api/engine-ids/adapter/revert", "document.querySelector('[data-t=\"engine-ids-adapter-revert\"]')"
        person.read(f"(eye.hold(), __caravan.refuse['{path}'] = {{ error: 'no such revision', status: 409 }})")
        self.reverted(person, button, f"{button} && !{button}.disabled")
        self.expect("the write is refused: the keyboard is on the button that asked for it", person.read("eye.at()"), "engine-ids-revert:E28:2")
        person.read(f"delete __caravan.refuse['{path}']")
        self.reverted(person, button, f"!{button} || {button}.dataset.tId !== 'E28:v2'")
        self.expect("the write is done and its button is gone: the keyboard is on the arrow of its row", person.read("eye.at()"), "engine-ids-toggle:E28")
        person.leave()

    def reverted(self, person, button, over):
        """The button pressed by Enter, its answer let go once the browser took the keyboard off it, and `over` waited for."""
        person.read(f"(delete eye.go, {button}.focus())")
        person.key("Enter", 13)
        person.wait(f"eye.go && {button}.disabled && document.activeElement === document.body")
        person.read("eye.go()")
        person.wait(over)

    def deletion(self):
        person = self.visit("ru", opened=("E7",))
        button = '[data-t="engine-version-remove"][data-t-id="v0.2.28"]'
        person.read(f"document.querySelector('{button}').focus()")
        person.key("Enter", 13)
        person.wait("document.querySelectorAll('.engine-ticks-notes p').length && !document.querySelector('[data-t=\"engine-ticks-do\"]').disabled")
        self.shoot(person, "version")
        person.key("Escape", 27)
        self.expect("Esc: nothing is deleted, the keyboard is on the version's button", person.read("[__caravan.calls.some(([, path]) => path.endsWith('/remove')), eye.at()]"), [False, "engine-ids-version:E7:v0.2.28"])
        person.key("Enter", 13)
        person.wait("document.querySelector('[data-t=\"engine-ticks-do\"]')?.disabled === false")
        self.expect("Tab comes to the red button after «Cancel»", person.tab(2), "do")
        person.key("Enter", 13)
        person.wait("!document.querySelector('dialog')")
        self.expect("the version goes: its button is shut, the keyboard is on the arrow of its row", person.read(f"[document.querySelector('{button}')?.disabled ?? null, eye.at()]"), [True, "engine-ids-toggle:E7"])
        person.read("__caravan.removed('strata')")
        person.wait("!eye.row('E7')")
        self.expect("the row went with its version: the keyboard is on the block, not nowhere", person.read("eye.at()"), "engine-ids-fold")
        person.leave()

    def beat(self):
        """The page drawn anew by what the machines say, on its own beat, while a person works in it."""
        person = self.visit("ru", opened=("E26",))
        switch = "eye.row('E26').querySelector('[data-engine-serve]')"
        person.wait(switch)
        person.press(".engine-ids-find")
        person.type("oll")
        person.key("ArrowLeft", 37)
        person.read(f"window.__first = [{switch}, document.activeElement, eye.row('E26')]")
        person.read("__caravan.serve({ kind: 'ollama' }, 'stopped')")
        person.wait(f"{switch}.dataset.engineServe === 'start'")
        self.expect("the server stopped by itself: the row says it, and the search, its words and its caret stand",
                    person.read(f"[eye.at(), document.activeElement.value, document.activeElement.selectionStart, document.activeElement === __first[1], eye.row('E26') === __first[2], eye.row('E26').dataset.tState]"),
                    ["engine-ids-find", "oll", 2, True, True, "open"])
        # A press half done while the page is drawn: the button goes down before the drawing and up after it.
        person.read(f"{switch}.scrollIntoView({{ block: 'center' }})")
        x, y = person.read(f"(() => {{ const r = eye.box({switch}); return [r.left + r.width / 2, r.top + r.height / 2]; }})()")
        self.mouse(person, x, y)
        self.mouse(person, x, y, "mousePressed", button="left", clickCount=1)
        person.read("(async () => { __caravan.engines.ollama.server.version = '0.12.2'; const asked = __caravan.calls.length; for (let i = 0; i < 200 && !eye.row('E26').innerText.includes('0.12.2'); i++) await new Promise((done) => setTimeout(done, 20)); })()")
        self.mouse(person, x, y, "mouseReleased", button="left", clickCount=1)
        person.wait(f"{switch}.dataset.engineServe === 'stop'")
        self.expect("a press half done outlives a drawing of the page", person.read("__caravan.calls.filter(([method]) => method === 'POST').map(([, path]) => path)"), ["/api/engines/start"])
        person.leave()

    def drag(self):
        person = self.visit("ru", opened=("E33",))
        order = "[...document.querySelectorAll('[data-t=\"engine-ids-row\"]')].map((row) => row.dataset.tId).slice(0, 4)"
        self.expect("the rows in their order", person.read(order), ["E21", "E33", "E7", "E32"])
        # The mouse starts the drag; past that point a headless Chrome is told of it by events of its own.
        self.chrome.call("Input.setInterceptDrags", {"enabled": True})
        x, y = person.read("(() => { const r = eye.box(eye.row('E7').querySelector('.engine-ids-grip')); return [r.left + r.width / 2, r.top + r.height / 2]; })()")
        up = person.read("eye.box(eye.row('E33')).top + 12")
        self.mouse(person, x, y)
        self.mouse(person, x, y, "mousePressed", button="left", clickCount=1, buttons=1)
        for step in (2, 5, 12):
            self.mouse(person, x + step, y - step, button="left", buttons=1)
        for kind in ("dragEnter", "dragOver"):
            self.dragged(kind, x, up)
        self.expect("the line where the row would land stands over the opened one", person.read("eye.row('E33').className.includes('is-drop-before')"), True)
        self.shoot(person, "drag")
        self.dragged("drop", x, up)
        self.mouse(person, x, up, "mouseReleased", button="left", clickCount=1)
        person.wait(f"{order}.join() === 'E21,E7,E33,E32'")
        self.expect("dropped there, it stands before the opened row, which stays opened", person.read("[...document.querySelectorAll('.engine-ids-row.is-open')].map((row) => row.dataset.tId)"), ["E33"])
        person.leave()

    def dragged(self, kind, x, y):
        self.chrome.call("Input.dispatchDragEvent", {"type": kind, "x": x, "y": y, "data": {"items": [{"mimeType": "text/plain", "data": "E7"}], "dragOperationsMask": 16}})

    def address(self):
        person = self.visit("ru", height=600, asks="&engine=ollama")
        person.wait("eye.row('E26').dataset.tState === 'open'")
        self.expect("the row the address names is opened and in sight, the others are shut", person.read("(() => { const r = eye.box(eye.row('E26')); return [r.top >= 0 && r.top < innerHeight / 2, document.querySelectorAll('.engine-ids-row.is-open').length]; })()"), [True, 1])
        person.leave()

    def finger(self):
        person = self.visit("ru", 640, 800)
        self.chrome.call("Emulation.setTouchEmulationEnabled", {"enabled": True})
        x, y = person.middle('[data-t-id="E21"] .engine-ids-name')
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
        time.sleep(.1)
        self.expect("a finger on the name brings no note over the page", person.read("!!document.querySelector('.engine-tip')"), False)
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
        person.wait("eye.row('E21').dataset.tState === 'open'")
        self.expect("it opens the row, where the note is", person.read("[!!document.querySelector('.engine-tip'), eye.row('E21').querySelector('.engine-row-note').checkVisibility()]"), [False, True])
        self.chrome.call("Emulation.setTouchEmulationEnabled", {"enabled": False})
        person.leave()


if __name__ == "__main__":
    sys.exit(main("engine rows in Chrome", {"eye": Eye, "hand": Hand}))
