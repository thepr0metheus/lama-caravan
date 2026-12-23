#!/usr/bin/env python3
"""The bar of what is not applied, in a real Chrome: the buttons of a saved build's settings are always on the screen, and what was applied over a
running process says in the same place that it waits for a restart (issue #652).

A number changed in «3 · Settings» of a running build showed its «Discard» and «Apply» at the end of the list, 590 px under the visible edge of
the block (a window of 1877×952). Where a bar stands, what it covers and whether a hand can press it only a browser knows, so this test
opens the block in a real headless Chrome: its real modules and every stylesheet of the page from this tree, the block drawn by the page's own
builder (MACHINE_BUILD, CellDetails, CELL_SETTINGS) over a made-up build of the contract's engine ID E1, with real keys, presses and touches.

Pinned, in four windows — 1680×1000, 1432×900, 1440×300 (lower than the page's stack: the page's body scrolls) and 393×852 by touch — and in the
page's six languages:
  * nothing changed: no bar, and no room kept for it — the list reaches the lower edge of the block;
  * a value changed: the bar stands at the lower edge of what is seen of the block, both buttons are whole on the screen and a press lands on them,
    wherever the list and the page are scrolled;
  * the bar coming and going moves nothing: the field typed into, the scroll of the list and of the page, the caret;
  * the field with the keyboard is never under the bar: typed into where the bar comes to stand, pressed while half hidden, reached by Tab, and typed
    into on a phone whose keyboard took the lower half of the window (there is no such keyboard here: the window is made that much lower);
  * a press in another row leaves the list where it is, though the field with the keyboard is scrolled out of sight, above the row pressed or below
    it: «▾», whose values are then all seen, a value of the open list, and a star or a name half under the bar;
  * the last row can be scrolled clear of the bar;
  * one value of an everyday name: the bar's words are seen whole; four long names: the bar grows no more, its words can be read to their end, its
    buttons are pressed all the same;
  * a reading of the board draws the page again and leaves the list where it was scrolled;
  * applied over the running process: the bar's place says so in whole words, with no button, at the lower edge of what is seen of the block, and the
    last row is clear of it; the readings of the same process leave it and move nothing; a new change takes its place, «Discard» gives it back;
    another process, and it goes with its room;
  * «Discard» and «Apply» pressed by a key (issue #750): the bar goes and the keyboard stays in its place, over the readings of the board too; Tab goes on
    to what follows the bar, Shift+Tab back to the end of the list, and to the buttons when the bar is there again.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it. What of it a stylesheet's text can say is
pinned in CI by scripts/test_machine_page_fit_css.py.

Run: python3 scripts/test_js_settings_bar_chrome.py
"""
import http.server
import json
import re
import shutil
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_js_build_focus import BoardPage, Chrome, ROOT  # noqa: E402

LANGUAGES = ("ru", "en", "de", "es", "zh", "ar")
#: (width, height, a finger rather than a mouse): the task's windows.
WINDOWS = ((1680, 1000, False), (1432, 900, False), (1440, 300, False), (393, 852, True))
#: What a phone's keyboard leaves of its window.
OVER_KEYBOARD = 500

#: The page: the boxes of static/index.html down to the machine's card, their classes as the page wears them, and in them the block of one saved
#: build. The map over the block is a box of its height; the build's form is made up, everything drawn is the page's own.
HARNESS = r"""<!doctype html><html lang="en" data-theme="dark"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
%LINKS%</head><body data-t-page="board"><header class="topbar" style="height:55px;box-sizing:border-box"></header>
<main id="topologyView" class="app-view topology-view active" data-view="topology"><section class="topology-board"><div class="topology-column topology-server-column">
<div class="topology-lanes nodes-on"><section class="lane-servers board-col"><div class="board-col-body board-scroll"><div id="boardMachineCards" class="machine-cards">
<div id="topologyLlamaServers" class="topology-stack nodes-mode"></div></div></div></section></div></div></section></main>
<button id="follows" style="position:fixed;inset:0 auto auto 0;opacity:0;pointer-events:none">What follows the block</button>
<script type="module">
const R = "/static/js/", KEY = "c22011";
const asked = new URLSearchParams(location.search);
localStorage.setItem("llamacppAdminLang", asked.get("lang"));
try {
  const { loadLanguage } = await import(R + "i18n-data.js");
  await loadLanguage(asked.get("lang"));
  const { BOARD_VIEW } = await import(R + "board-view.js");
  BOARD_VIEW.mark();
  const { MACHINE_BUILD: b } = await import(R + "machine-build.js");
  const { MachinePanes } = await import(R + "machine-head.js");
  const { CELL_SETTINGS: settings } = await import(R + "cell-settings.js");
  const { CellDetails } = await import(R + "cell-details.js");
  const { AliasCatalogReader } = await import(R + "build-values.js");
  const { AliasFavorites } = await import(R + "alias-favorites.js");
  const { setState, topology, TOPOLOGY_READINGS } = await import(R + "state.js");
  const { SettingsRun } = await import(R + "settings-run.js");
  const { t } = await import(R + "i18n.js");
  setState({ runners: (await (await fetch("/contract/controller.json")).json()).runners });
  const BV = await (await fetch("/contract/build_values.json")).json();
  // The value changed alone has an everyday name; four more have names as long as an operator writes them: words that wrap, and one word that does not.
  const LONG = { batch: "Параллельные запросы", "top-k": "A name an operator wrote as a whole sentence, to remember what it was for", "min-p": "Der_Name_eines_Alias_ohne_ein_einziges_Leerzeichen_darin_und_laenger_als_die_Zeile_eines_Telefons",
                 "top-p": "Ещё одно имя длиной в целое предложение, чтобы строка не поместилась", temperature: "The fourth long name, and there's a fifth change after it" };
  for (const alias of BV.aliases) if (LONG[alias.id]) alias.name = LONG[alias.id];
  AliasCatalogReader.PAGE.data = { groups: BV.groups, aliases: BV.aliases, unread: 0, roles: BV.aliases.filter((a) => a.role).map((a) => ({ id: a.role, holder: a.id })),
    engineIds: BV.engineIds.map((row) => ({ ...row, fromCommands: true })) };
  const board = { editable: true, engine: "llama-server", engineId: "E1", config: { RUNNER: "llama-server" }, provenance: null,
                  values: { context: "8192", parallel: "2", temperature: "0.6", "top-p": "0.9", "top-k": "40", "min-p": "0.1", batch: "512" } };
  const form = { key: "", values: null, saved: { ...board.values }, held: { hostId: "" }, heard: {},
    holds: (key) => !!form.key && form.key === String(key), cellId: () => form.key, runner: () => "llama-server", engineId: () => "E1", hostId: () => "", element: () => null,
    fill: (key) => { form.key = String(key); form.values = { ...form.saved }; form.say("filled"); return true; },
    read: () => ({ ...board.config }), readAs: () => form.read(), valuesNow: () => ({ ...form.values }), putValues: (next) => { form.values = { ...next }; }, mount: () => true,
    // The controller keeps what is sent, and the page hears its answer, as the real save tells it (remote-cells.js submitRemoteLlamaStart).
    // Its question is a window, which takes the keyboard from the bar and leaves it to nobody.
    save: async () => { document.activeElement?.blur?.(); form.say("answered"); SettingsRun.saved(KEY, { config: form.read(), values: form.valuesNow(), engineId: "E1" }); form.saved = { ...form.values }; board.values = { ...form.saved };
      form.say("saved", { config: form.read(), values: form.valuesNow(), engineId: "E1", cacheModels: false }, KEY); return true; },
    on: (kind, fn) => { (form.heard[kind] ||= []).push(fn); }, say: (kind, ...said) => { for (const fn of form.heard[kind] || []) fn(...said); } };
  // The stars' writes get no answer: what is looked at is the press, not the drawing that comes after it.
  settings.bind(document, { form, admin: () => true, catalog: { data: { sets: [], meanings: [] }, read: async () => ({}), favorites: new AliasFavorites(() => new Promise(() => {})) } });
  const lane = document.getElementById("topologyLlamaServers");
  // The board's reading: its rows held by the page, the machine's lane drawn whole, as topology-render.js draws it, and the tab told of it. `told` is what it
  // said last, so every drawing differs. `process`: the pid of what runs.
  let told = 0, process = 41;
  const draw = (pid = process) => {
    told += 1;
    process = pid;
    const server = { clientId: "box", cellId: KEY, phase: "running", pid, startedAt: pid * 1000, engineId: "E1", slotConfig: board.config, slotValues: board.values };
    TOPOLOGY_READINGS.land(TOPOLOGY_READINGS.setOut(), { ...topology, nodes: [{ id: "box", servers: [server] }] });
    const details = new CellDetails({ key: KEY, name: "Model · Q4", runner: "llama-server", settings: { editor: settings.html(KEY, board) }, footSlot: true,
      foot: settings.footHtml(KEY, { running: true }), running: true });
    const cell = { details, quant: "Q4", runner: "llama.cpp", runnerId: "llama-server" };
    const block = b.html(null, BOARD_VIEW.machine, { runners: { rows: [{ id: "llama-server" }], gate: () => ({ ok: true }) },
      inspection: { id: KEY, name: "Model", line: null, title: `Model · Q4 · ${told}`, server, cell, facts: { quant: "Q4", sets: "parallel 2", verdict: "GPU 0" } } });
    MachinePanes.replace(lane, `<section class="node-card machine-page online"><div class="ui-win ui-win--page"><div class="ui-win-head" style="height:51px;box-sizing:border-box"></div>`
      + `<div class="ui-win-body"><div class="machine-grid"><div class="machine-top"><section class="machine-map" style="height:394px;box-sizing:border-box"></section>${block}</div></div></div></div></section>`);
    b.mounted(document);
    settings.followBoard(document);
  };
  b.inspected = KEY;
  b.nodes.set(KEY, "params");
  draw();
  await settings.open(KEY, document);
  document.querySelector("[data-cell-settings-only]").click();   // every row of the ID, not only the ones that hold a value: a long list
  draw();

  const one = (q) => document.querySelector(q);
  const list = () => one("[data-stage-list]") || one("[data-build-stage]");
  const outer = () => { const body = one(".ui-win-body"); return body.scrollHeight > body.clientHeight + 1 && getComputedStyle(body).overflowY === "auto" ? body : document.scrollingElement; };
  const box = (el) => { const r = el?.getBoundingClientRect(); return r ? { top: r.top, bottom: r.bottom, left: r.left, right: r.right, height: r.height } : null; };
  // Whether a press lands on `el`: whole on the screen, and what lies at its middle and at its two ends is it.
  const pressable = (el) => {
    const r = box(el);
    if (!r || r.top < 0 || r.bottom > innerHeight || r.left < 0 || r.right > innerWidth) return false;
    return [.1, .5, .9].every((at) => { const top = document.elementFromPoint(r.left + (r.right - r.left) * at, (r.top + r.bottom) / 2); return !!top && (el === top || el.contains(top)); });
  };
  const field = (id) => one(`[data-cell-settings-value="${id}"]`);
  window.__page = {
    draw, waits: () => t("savedAfterRestart"),
    // The tab hears a reading and nothing is drawn, as while a field is typed into: the button under the hand is the same one.
    followed: () => { const was = one("[data-cell-window-apply]"); settings.followBoard(document); return !!was && was === one("[data-cell-window-apply]"); },
    look: () => {
      const held = document.activeElement?.closest?.("[data-cell-settings-view]") ? document.activeElement : null;
      const foot = one("[data-cell-window-foot]"), words = one(".cw-dirty-text"), block = box(one('[data-t="machine-build"]'));
      const bar = foot.firstElementChild ? box(foot) : null;
      const of = held ? box(held) : null;
      return { bar, kept: foot.getBoundingClientRect().height, block, list: box(list()), stage: box(one("[data-build-stage]")), seen: Math.min(block.bottom, innerHeight), top: list().scrollTop, outer: outer().scrollTop,
        buttons: [pressable(one("[data-cell-window-discard]")), pressable(one("[data-cell-window-apply]"))], many: foot.querySelectorAll("button").length, says: words?.textContent || "",
        read: words ? { cut: words.scrollHeight - words.clientHeight, scrolls: getComputedStyle(words).overflowY, wide: words.scrollWidth - words.clientWidth } : null,
        held: held ? { id: held.dataset.cellSettingsValue || held.id || held.className, box: of, value: held.value, caret: held.selectionStart ?? null,
                       under: !!bar && of.bottom > bar.top + .5 && of.top < bar.bottom - .5, cut: of.bottom > innerHeight + .5 || of.bottom > box(list()).bottom + .5 } : null };
    },
    box: (id) => box(field(id)), seen: (q) => pressable(one(q)),
    part: (id, q) => box(one(`[data-cw-alias="${id}"] ${q}`)),
    // The values of the open list: each one's word, and whether a press lands on all of it.
    values: () => [...document.querySelectorAll(".vc-pop:not([hidden]) [role=option]")].map((el) => [el.dataset.vcValue, pressable(el)]),
    // How far the list is to be scrolled for the part `q` of the row of `id` to stand with its lower edge `up` px over the lower edge of what is seen of the list.
    far: (id, q, up) => one(`[data-cw-alias="${id}"] ${q}`).getBoundingClientRect().bottom - (Math.min(list().getBoundingClientRect().bottom, innerHeight) - up),
    // How much of the list is seen: a low window has the page's head over its upper end.
    clear: () => { const r = list().getBoundingClientRect(), x = r.left + r.width / 2, bottom = Math.min(r.bottom, innerHeight); let top = Math.max(0, Math.ceil(r.top));
      while (top < bottom && !list().contains(document.elementFromPoint(x, top))) top += 1;
      return bottom - top; },
    scroll: (by) => { list().scrollTop += by; },
    last: () => { const rows = [...document.querySelectorAll("[data-cw-alias]:not(.cws-off)")]; return box(rows[rows.length - 1]); },
    // The list scrolled so that `id` stands with its lower edge `up` px over the lower edge of what is seen of the block.
    place: (id, up) => {
      const el = field(id), room = list(), page = outer();
      page.scrollTop = page.scrollHeight;
      room.scrollTop += el.getBoundingClientRect().bottom - (Math.min(room.getBoundingClientRect().bottom, innerHeight) - up);
    },
    end: () => { const page = outer(); page.scrollTop = page.scrollHeight; list().scrollTop = list().scrollHeight; },
    away: () => { list().scrollTop = 0; outer().scrollTop = Math.max(0, outer().scrollTop - 40); },
    hold: (name) => one(name === "place" ? "[data-cell-window-foot]" : `[data-cell-window-${name}]`).focus(),
    keyboard: () => { const at = document.activeElement, stops = [...list().querySelectorAll("a[href], button:not([disabled]), input, select, textarea, summary")].filter((el) => el.getClientRects().length);
      return at === one("[data-cell-window-foot]") ? "the bar's place" : at.id === "follows" ? "what follows" : at === stops.at(-1) ? "the end of the list" : at.dataset?.t || at.tagName; },
    select: (id) => field(id).select(), blur: () => document.activeElement?.blur?.(),
    // What scrolls around the block: the page's body in a wide window, the document in a narrower one.
    room: () => parseFloat(getComputedStyle(innerWidth > 1100 ? one(".ui-win-body") : document.documentElement).scrollPaddingBlockEnd) || 0,
  };
} catch (error) { window.__failed = String(error?.stack || error); }
window.__ready = true;
</script></body></html>
"""


class SettingsPage:
    """The page in one Chrome, in one language, and the hands on it."""

    def __init__(self, chrome, server, lang):
        self.chrome, self.touch, self.url = chrome, False, f"http://127.0.0.1:{server.server_port}/machine?host=box&lang={lang}"

    def open(self, width, height, touch):
        self.touch = touch
        self.size(width, height)
        self.chrome.call("Emulation.setTouchEmulationEnabled", {"enabled": touch})
        self.chrome.call("Page.navigate", {"url": self.url})
        for _ in range(200):
            if self.chrome.eval("window.__ready === true"):
                break
            time.sleep(.1)
        failed = self.chrome.eval("window.__failed || (window.__ready ? '' : 'the test page did not come up')")
        if failed:
            raise RuntimeError(failed)

    def size(self, width, height):
        self.chrome.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": self.touch})

    def ask(self, words):
        return self.chrome.eval(f"window.__page.{words}")

    def look(self):
        return self.ask("look()")

    def press_at(self, x, y):
        if self.touch:
            self.chrome.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
            self.chrome.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
            time.sleep(.05)
        else:
            for kind in ("mousePressed", "mouseReleased"):
                self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "left", "clickCount": 1})

    def press(self, box, down=.5):
        self.press_at((box["left"] + box["right"]) / 2, box["top"] + (box["bottom"] - box["top"]) * down)

    def type(self, alias, word):
        """The value of `alias` typed anew where it stands: a press on it, all of it chosen, the keys."""
        self.press(self.ask(f"box({json.dumps(alias)})"))
        self.ask(f"select({json.dumps(alias)})")
        for key in word:
            self.chrome.key(key, ord(key))
        time.sleep(.05)

    def turn(self, alias, part, up):
        """The list scrolled by the wheel (by itself, under a finger) until `part` of the row of `alias` stands with its lower edge `up` px over the
        lower edge of what is seen of the list. The keyboard stays where it was."""
        far = f"far({json.dumps(alias)}, {json.dumps(part)}, {up})"
        if self.touch:
            self.ask(f"scroll({far.replace('far(', 'window.__page.far(', 1)})")
            return
        box = self.look()["list"]
        self.chrome.call("Input.dispatchMouseEvent", {"type": "mouseWheel", "x": (box["left"] + box["right"]) / 2, "y": (max(box["top"], 0) + box["bottom"]) / 2,
                                                      "deltaX": 0, "deltaY": self.ask(far)})
        for _ in range(60):   # the wheel's way takes a few frames
            if abs(self.ask(far)) < 1:
                return
            time.sleep(.03)
        raise RuntimeError(f"the wheel did not bring the row of «{alias}» where it was turned to")

    def button(self, name):
        self.press(self.chrome.eval(f"(() => {{ const r = document.querySelector('[data-cell-window-{name}]').getBoundingClientRect(); return {{ left: r.left, right: r.right, top: r.top, bottom: r.bottom }}; }})()"))
        time.sleep(.1)


class SettingsBarTest:
    def __init__(self, page, where):
        self.page, self.where, self.problems = page, where, []

    def expect(self, what, holds, seen):
        if not holds:
            self.problems.append(f"{self.where}: {what} — {seen}")

    def stands(self, what, look):
        """The bar where it belongs: at the lower edge of what is seen of the block, its two buttons pressed where they stand."""
        bar = look["bar"]
        self.expect(f"{what}: the bar stands at the lower edge of what is seen of the block", bool(bar) and abs(bar["bottom"] - look["seen"]) <= 1.5, (bar, look["seen"]))
        self.expect(f"{what}: both buttons are on the screen and a press lands on them", look["buttons"] == [True, True], (look["buttons"], bar, look["seen"]))

    def in_sight(self, what, look):
        held = look["held"]
        self.expect(f"{what}: the field with the keyboard is in sight, not under the bar", bool(held) and not held["under"] and not held["cut"], (held, look["bar"], look["list"]))

    def waits(self, what, look):
        """The line of what was applied, where the bar stood: whole words, no button, at the lower edge of what is seen of the block."""
        bar, words = look["bar"], look["read"] or {}
        self.expect(f"{what}: the line stands at the lower edge of what is seen of the block", bool(bar) and abs(bar["bottom"] - look["seen"]) <= 1.5, (bar, look["seen"]))
        self.expect(f"{what}: it says that the settings wait for a restart, in whole words and with no button",
                    look["says"] == self.page.ask("waits()") and look["many"] == 0 and words.get("cut", 1) <= 0 and words.get("wide", 1) <= 0, (look["says"], look["many"], words))

    def by_keys(self):
        """«Discard» and «Apply» by a key: where the keyboard is after it, and where Tab goes on from there."""
        page = self.page
        BACK = 8   # Shift, as the protocol counts the modifiers

        def tab(modifiers=0):
            for kind in ("keyDown", "keyUp"):
                page.chrome.call("Input.dispatchKeyEvent", {"type": kind, "key": "Tab", "windowsVirtualKeyCode": 9, "modifiers": modifiers})
            return page.ask("keyboard()")

        for name in ("discard", "apply"):
            page.ask('place("batch", 90)')
            page.type("batch", "3" if name == "discard" else "2")
            page.ask(f'hold("{name}")')
            page.chrome.key(" ", 32)
            time.sleep(.15)
            seen = [page.ask("keyboard()")]
            page.ask("draw()")
            seen += [page.ask("keyboard()"), tab()]
            page.ask('hold("place")')
            seen.append(tab(BACK))
            self.expect(f"«{name}» by a key: the keyboard stands in the bar's place, also after a reading; Tab goes on after it, Shift+Tab to the end of the list",
                        seen == ["the bar's place", "the bar's place", "what follows", "the end of the list"], seen)
        page.ask('place("batch", 90)')
        page.type("batch", "5")
        page.ask('hold("place")')
        seen = [tab(), tab()]
        self.expect("the bar is there again: Tab goes from its place to its buttons", seen == ["cell-window-discard", "cell-window-apply"], seen)
        page.button("discard")

    def aside(self, phone):
        """A press in a row that has not the keyboard, the field that has it scrolled out of sight: brought back, that field would take the pressed row
        from under the hand. «▾» and a value of its list leave the keyboard where it is (value-combo.js), a star takes it, a name takes it from all."""
        page = self.page
        LIST = 135   # a list of four values and the gap over it
        for typed, other in (("threads", "rope-scaling"), ("context-checkpoints", "draft-kv-cache")):
            def scrolled(part, up):
                page.ask(f'place("{typed}", {160 if phone else 90})')
                page.type(typed, "6")
                page.turn(other, part, up())
                look = page.look()
                field, bar = look["held"] or {"id": ""}, look["bar"]
                self.expect(f"«{typed}» typed: it keeps the keyboard, out of sight, and the bar stands", field["id"] == typed and bool(bar)
                            and (field["box"]["bottom"] <= look["list"]["top"] or field["box"]["top"] >= look["list"]["bottom"]), (field, look["list"], bar))
                return look

            def stays(what, was):
                look = page.look()
                self.expect(f"«{typed}» typed, {what}: the list and the page stay where they were scrolled", (look["top"], look["outer"]) == (was["top"], was["outer"]),
                            (was["top"], look["top"], was["outer"], look["outer"]))

            was = scrolled(".vc-field", lambda: min(LIST, page.ask("clear()") - 40))
            page.press(page.ask(f'part("{other}", "[data-vc-toggle]")'))
            time.sleep(.1)
            stays(f"«▾» of «{other}» pressed", was)
            values = page.ask("values()")
            fits = page.ask("clear()") - 40 >= LIST   # a phone's list is lower than that where the bar's words take three lines
            self.expect(f"«{typed}» typed, «▾» of «{other}» pressed: every value of its list is seen", len(values) >= 4 and all(seen for _, seen in values[:None if fits else 1]), (fits, values))
            word = next((word for word, seen in reversed(values) if seen), None)
            page.press(page.ask(f'part("{other}", "[data-vc-value=\\"{word}\\"]")'))
            time.sleep(.1)
            stays(f"the value «{word}» of «{other}» taken from its list", was)
            self.expect(f"the value «{word}» of «{other}» taken from its list: the field says it", page.look()["held"]["value"] == word, page.look()["held"])
            for part, what in (("[data-cell-settings-star]", "star"), (".bv-name b", "name")):
                box = page.ask(f'part("{other}", "{part}")')
                was = scrolled(part, lambda: (box["top"] - box["bottom"]) / 2)
                half = page.ask(f'part("{other}", "{part}")')
                page.press_at((half["left"] + min(half["right"], half["left"] + 30)) / 2, (half["top"] + was["list"]["bottom"]) / 2)
                time.sleep(.05)
                stays(f"the {what} of «{other}» pressed while half under the bar", was)
            page.button("discard")

    def run(self, phone):
        page = self.page
        # Nothing changed: no bar, no room for it.
        still = page.look()
        self.expect("nothing changed: no bar and no room for it", still["bar"] is None and still["kept"] == 0, still)
        self.expect("nothing changed: the list reaches the lower edge of the block", abs(still["list"]["bottom"] - still["stage"]["bottom"]) <= 1, (still["list"], still["stage"]))
        # The field typed into in the middle of the list: the bar comes, and nothing moves.
        page.ask('place("batch", 110)' if not phone else 'place("batch", 140)')
        page.press(page.ask('box("batch")'))
        page.ask('select("batch")')
        before = page.look()
        page.chrome.key("7", ord("7"))
        time.sleep(.05)
        after = page.look()
        self.stands("one value changed", after)
        self.expect("one value changed: the bar's words are seen whole", (after["read"] or {}).get("cut", 1) <= 0, (after["read"], after["says"]))
        self.in_sight("one value changed", after)
        self.expect("the bar comes and nothing moves: the field, the list, the page, the caret",
                    abs(after["held"]["box"]["top"] - before["held"]["box"]["top"]) < .6 and (after["top"], after["outer"]) == (before["top"], before["outer"])
                    and (after["held"]["value"], after["held"]["caret"]) == ("7", 1), (before["held"], after["held"], before["top"], after["top"], before["outer"], after["outer"]))
        # Wherever it is scrolled the bar stands; the last row can be read over it.
        page.ask("end()")
        ended, last = page.look(), page.ask("last()")
        self.stands("the list at its end", ended)
        self.expect("the list at its end: the last row stands clear of the bar", last["bottom"] <= (ended["bar"] or ended["block"])["top" if ended["bar"] else "bottom"] + .5, (last, ended["bar"]))
        page.ask("away()")
        self.stands("the list at its start", page.look())
        # A reading of the board: the page drawn again, the list where it was. The keyboard is not in it: with it the page waits (topology-render.js).
        page.ask("blur()")
        page.ask('place("batch", 120)')
        was = page.look()
        page.ask("draw()")
        drawn = page.look()
        self.expect("a reading of the board leaves the list and the page where they were scrolled", (drawn["top"], drawn["outer"]) == (was["top"], was["outer"]) and was["top"] > 0, (was["top"], drawn["top"], was["outer"], drawn["outer"]))
        self.stands("after a reading of the board", drawn)
        # Discard: the bar goes with its room, and what is read stays where it was.
        page.button("discard")
        gone = page.look()
        self.expect("Discard: no bar and no room for it", gone["bar"] is None and gone["kept"] == 0, gone["kept"])
        self.expect("Discard: the list stays where it was scrolled", gone["top"] == drawn["top"], (drawn["top"], gone["top"]))
        # The field typed into where the bar comes to stand.
        page.ask('place("batch", 4)')
        page.type("batch", "6")
        low = page.look()
        self.stands("typed at the lower edge", low)
        self.in_sight("typed at the lower edge", low)
        self.expect("typed at the lower edge: the word and the caret are kept", (low["held"] or {}).get("value") == "6" and low["held"]["caret"] == 1, low["held"])
        # A press on a field half under the bar.
        page.ask("blur()")
        page.ask('place("batch", 0)')
        bar = page.look()["bar"]
        if bar:
            page.ask(f'place("batch", {bar["height"] - 12})')
            half = page.ask('box("batch")')
            page.press_at((half["left"] + half["right"]) / 2, (half["top"] + min(half["bottom"], page.look()["bar"]["top"])) / 2)
            time.sleep(.05)
            self.in_sight("pressed while half under the bar", page.look())
        # Tab, from field to field down the list.
        page.ask("away()")
        page.ask('place("batch", 200)')
        page.press(page.ask('box("batch")'))
        hidden = []
        for _ in range(24):
            page.chrome.key("Tab", 9)
            look = page.look()
            if look["held"] and (look["held"]["under"] or look["held"]["cut"]):
                hidden.append(look["held"]["id"])
        self.expect("Tab: no field it reaches is under the bar", not hidden, hidden)
        # A phone's keyboard takes the lower half of the window from under a field, and the next key is typed there.
        if phone:
            page.ask('place("batch", 120)')
            page.press(page.ask('box("batch")'))
            page.size(phone[0], OVER_KEYBOARD)
            time.sleep(.15)
            page.chrome.key("5", ord("5"))
            time.sleep(.05)
            keyed = page.look()
            self.in_sight("over a phone's keyboard", keyed)
            self.stands("over a phone's keyboard", keyed)
            page.size(*phone)
            time.sleep(.1)
        # Five changes, four of them with long names: the bar keeps its height, its words are read to the end.
        for alias, word in (("temperature", "1"), ("top-p", "0"), ("top-k", "9"), ("min-p", "0"), ("parallel", "3")):
            page.ask(f'place("{alias}", {160 if phone else 90})')
            page.type(alias, word)
        full = page.look()
        self.stands("five changes with long names", full)
        self.in_sight("five changes with long names", full)
        words = full["read"] or {}
        self.expect("five changes with long names: what does not fit can be scrolled to, none of it cut", (words.get("cut", 1) <= 0 or words.get("scrolls") == "auto") and words.get("wide", 1) <= 0, words)
        self.expect("the room what holds the list keeps for the bar is no less than the bar", bool(full["bar"]) and full["bar"]["height"] <= page.ask("room()") + .5, (full["bar"], page.ask("room()")))
        self.expect("a reading leaves the buttons themselves, also with an apostrophe in a name", page.ask("followed()"), full["says"])
        # Apply over the running process: the bar's place says that the settings wait for its restart.
        page.button("apply")
        self.waits("Apply", page.look())
        page.ask("end()")
        ended, last = page.look(), page.ask("last()")
        self.waits("Apply, the list at its end", ended)
        self.expect("Apply, the list at its end: the last row stands clear of the line", last["bottom"] <= (ended["bar"] or ended["block"])["top" if ended["bar"] else "bottom"] + .5, (last, ended["bar"]))
        page.ask("blur()")
        page.ask('place("batch", 120)')
        was = page.look()
        page.ask("draw()")
        drawn = page.look()
        self.waits("after a reading of the same process", drawn)
        self.expect("a reading of the same process moves nothing", (drawn["top"], drawn["outer"]) == (was["top"], was["outer"]) and was["top"] > 0, (was["top"], drawn["top"], was["outer"], drawn["outer"]))
        page.type("batch", "4")
        again = page.look()
        self.stands("changed again", again)
        self.in_sight("changed again", again)
        page.button("discard")
        self.waits("Discard after Apply", page.look())
        page.ask("draw(42)")
        gone = page.look()
        self.expect("another process: no line and no room for it", gone["bar"] is None and gone["kept"] == 0, (gone["bar"], gone["says"], gone["kept"]))
        self.expect("another process: the list reaches the lower edge of the block", abs(gone["list"]["bottom"] - gone["stage"]["bottom"]) <= 1, (gone["list"], gone["stage"]))
        self.by_keys()
        self.aside(phone)
        return self.problems


class Runner:
    def problems_in(self, lang, server, binary):
        chrome, found = Chrome(binary), []
        try:
            chrome.open("about:blank")
            page = SettingsPage(chrome, server, lang)
            for width, height, touch in WINDOWS:
                page.open(width, height, touch)
                found += SettingsBarTest(page, f"{lang} {width}×{height}").run((width, height) if touch else None)
        except (RuntimeError, TypeError) as error:
            found.append(f"{lang}: {error}")
        finally:
            chrome.close()
        return found

    def run(self, languages=LANGUAGES):
        binary = Chrome.find()
        if not binary:
            print("SKIPPED: Chrome not found")
            return 0
        links = re.findall(r'<link rel="stylesheet" href="/css/[^"]+">', (ROOT / "static" / "index.html").read_text(encoding="utf-8"))
        harness = Path(tempfile.mkdtemp(prefix="caravan-bar-page-")) / "page.html"
        harness.write_text(HARNESS.replace("%LINKS%", "\n".join(links).replace('href="/css/', 'href="/static/css/')), encoding="utf-8")
        http.server.ThreadingHTTPServer.request_queue_size = 512
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), BoardPage)
        server.daemon_threads = True
        server.harness = harness
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            with ThreadPoolExecutor(3) as pool:
                problems = [one for found in pool.map(lambda lang: self.problems_in(lang, server, binary), languages) for one in found]
        finally:
            server.shutdown()
            shutil.rmtree(harness.parent, ignore_errors=True)
        if problems:
            print(f"settings bar FAILED ({len(problems)}):\n  - " + "\n  - ".join(problems))
            return 1
        print(f"settings bar OK: {len(languages)} languages × {len(WINDOWS)} windows — the buttons are on the screen while a change waits, the field with the keyboard is never under them, "
              "nothing moves when they come or go or another row is pressed, and what was applied says that it waits for a restart until another process runs")
        return 0


if __name__ == "__main__":
    sys.exit(Runner().run(tuple(sys.argv[1:]) or LANGUAGES))
