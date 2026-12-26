#!/usr/bin/env python3
"""The Model step of a machine's page in a real Chrome (issue #747): its name at the left, its card at the right.

What a name takes, where it stands while it travels and what of the block has to be scrolled only a browser knows. So this test draws the
machine's page over the real modules and stylesheets of this tree, with made-up models, and does what a person does: the mouse, the keys and a
finger are Chrome's own (Input.dispatch…).

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it.

Run: python3 scripts/test_js_model_card_chrome.py [--only words-of-a-case] [--shots DIR]
"""
import argparse
import base64
import http.server
import json
import re
import sys
import tempfile
import threading
import time
import traceback
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_js_build_focus import BoardPage, Chrome, ROOT  # noqa: E402

PAGE = r"""
<body><main class="app-view topology-view active"><section class="topology-board">
<div class="topology-column topology-server-column"><div class="topology-lanes nodes-on">
<section class="lane-servers board-col"><div class="board-col-body">
<div class="machine-cards"><div id="topologyLlamaServers" class="topology-stack nodes-mode"></div></div>
</div></section></div></div></section></main><div id="toast"></div>
<script type="module">
try {
// No controller answers here, so what the page asks one for is refused at once. A refusal that comes late, on a loaded computer, writes the
// block anew between a press and its release, and the press is lost.
window.fetch = async () => { throw new TypeError("no controller in the test"); };
const { BOARD_VIEW } = await import("/static/js/board-view.js");
BOARD_VIEW.mark();
const { MACHINE_PICK, MachineHeadLive, MachineMap, MachinePanes } = await import("/static/js/machine-head.js");
const { MACHINE_BUILD: build } = await import("/static/js/machine-build.js");
const { RoomScroll } = await import("/static/js/room-scroll.js");
const { MACHINE_MODELS: models } = await import("/static/js/machine-models.js");
const { NodesLane } = await import("/static/js/nodes-lane.js");
const { MachineLane } = await import("/static/js/machine-lane.js");
const { setState, setTopology } = await import("/static/js/state.js");
const { setLang, initLanguage } = await import("/static/js/i18n.js");
const { PATH_LINE } = await import("/static/js/launch-path-line.js");
const { MODEL_TEXT } = await import("/static/js/model-text.js");
const { MachineDrawer } = await import("/static/js/machine-drawer.js");
const { CELL_SETTINGS } = await import("/static/js/cell-settings.js");
PATH_LINE.bind(document);
MachineDrawer.bind(document, () => null);
const made = JSON.parse(document.getElementById("made-up").textContent);
await initLanguage();
await setLang("ru");
const node = { id: "box", name: "Test", online: true, servers: made.servers, cpu: { ram: { totalGb: 128, usedGb: 40 }, loadPct: 20 },
  gpus: [0, 1].map((index) => ({ index, name: `NVIDIA RTX ${index}`, memoryTotalMiB: 24576, memoryUsedMiB: 512, memoryFreeMiB: 21000 })) };
const topology = { nodes: [node], modelRatings: made.ratings };
setState({ models: made.rows, artifacts: made.folders, runners: made.runners || [] });
setTopology(topology);
const root = document.getElementById("topologyLlamaServers"), live = new MachineHeadLive();
// The settings of a saved build are told of every drawing, as topology-render.js tells them.
const mounted = () => CELL_SETTINGS.mounted();
const draw = () => {
  MachinePanes.replace(root, NodesLane.nodesLaneHtml(BOARD_VIEW.machine), mounted);
  build.mounted(document);
  models.mounted(document);
};
const patch = () => live.patch(root, MachineLane.machineHeadOf(node), mounted);
const said = [], sent = [], copied = [];
const notify = (words) => said.push(words);
MODEL_TEXT.bind(document, { redraw: draw, notify, bring: RoomScroll.bring });
// What is copied stays in the page: the clipboard of the computer the test runs on is a person's. `secure` false is a page without HTTPS.
const clipboard = (secure) => Object.defineProperty(navigator, "clipboard", { configurable: true, value: secure ? { writeText: async (text) => { copied.push(text); } } : undefined });
document.execCommand = () => { copied.push(document.activeElement.value); return true; };
clipboard(true);
const maps = { note: "notes", params: "params", comment: "comments" };
build.read = "read"; build.warnings = {}; build.sets = [];
build.bind(document, { admin: () => true, models, trainNode: () => node, patch, redraw: draw, write: async () => null, saved: () => {},
  notes: () => ({ texts: models.texts, unread: models.unread }) });
MACHINE_PICK.bind(document, { redraw: draw, notify, marked: (model, presses) => models.marked(document, model, presses),
  save: async (model, kind) => {
    if (page.refuses) throw new Error(page.refuses);
    topology.modelRatings = { ...topology.modelRatings, [model]: (topology.modelRatings[model] || 0) + (kind === "like" ? 1 : -1) };
    return { rating: topology.modelRatings[model] };
  } });
models.bind(document, { redraw: draw, admin: () => true, notify, leave: () => { build.inspect(""); MACHINE_PICK.release(""); },
  read: async () => { if (page.silent) return new Promise(() => {}); if (page.failing) throw new Error("no answer"); return structuredClone(made.notes); },
  write: async (model, field, note) => {
    sent.push({ model, field, note });
    if (page.slow) await new Promise((done) => { page.answer = done; });
    if (page.refuses) throw new Error(page.refuses);
    if (field === "engineNote") made.notes.runners.find((row) => row.id === model).note = note.trim();   // an engine's note stands in its row
    else made.notes[maps[field]][model] = note.trim();
    return { ok: true, note: note.trim() };
  } });
const node$ = (step) => document.querySelector(`[data-build-step="${step}"]`);
const page = window.page = { draw, patch, said, sent, copied, clipboard, made, node, topology, build, models, setLang, node$,
  // A model picked, its step shown: what a press on its row of the list and one on the step do. `texts` false: the texts are not waited for.
  async show(name, texts = true) { models.pick(name); if (texts) await models.readTexts(); draw(); build.step = "model"; draw(); },
  inspect(id, step) { build.inspect(id, step); draw(); },
  // The words of a step, the box they stand in and where they are drawn now: the numbers a person's eye reads.
  words(step = "model") {
    const button = node$(step), strong = button.querySelector("strong"), range = document.createRange();
    range.selectNodeContents(strong);
    const box = strong.getBoundingClientRect(), text = range.getBoundingClientRect(), outer = button.getBoundingClientRect(), small = button.querySelector("small").getBoundingClientRect();
    return { said: strong.textContent, height: outer.height, room: box.width, text: text.width, from: text.left - box.left, to: text.right - box.right, edge: box.left - small.left,
             lines: Math.round(box.height / parseFloat(getComputedStyle(strong).lineHeight)), end: getComputedStyle(strong.firstElementChild || strong).textOverflow, right: outer.right - box.right };
  },
  // The block of the step as an eye reads it: its facts, its links, its parts, each with its words, its presses and where they stand.
  block() {
    const at = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }; };
    const words = (el) => el.innerText.replace(/\s+/g, " ").trim(), all = (el, what) => [...(el?.querySelectorAll(what) || [])];
    const stage = document.querySelector("[data-build-stage]"), row = stage.querySelector('[data-t="machine-build-model"]'), card = stage.querySelector('[data-t="machine-build-texts"]');
    const press = (el) => ({ hook: el.dataset.t, says: words(el), named: el.getAttribute("aria-label") || words(el), hover: el.title, shut: !!el.disabled, at: at(el) });
    const inner = getComputedStyle(stage);
    return {
      stage: { ...at(stage), high: stage.clientHeight, holds: stage.scrollHeight, wide: stage.clientWidth, spread: stage.scrollWidth, scrolled: stage.scrollTop,
               from: stage.getBoundingClientRect().left + parseFloat(inner.paddingLeft), to: stage.getBoundingClientRect().left + stage.clientWidth - parseFloat(inner.paddingRight) },
      facts: all(row, "dt").map((name) => { const value = name.nextElementSibling; return { name: words(name), says: words(value), hover: value.closest("[title]")?.title || "", at: at(name), value: at(value), quiet: getComputedStyle(value).color }; }),
      links: all(row, "a").map((a) => ({ says: words(a), href: a.getAttribute("href"), target: a.target, rel: a.rel, mark: !!a.querySelector("svg"), at: at(a) })),
      rating: all(row, "[data-model-rate]").map(press), count: all(row, '[data-t="model-mark-count"]').map((one) => words(one)).join(""),
      card: card && at(card),
      parts: all(card, '[data-t="machine-build-text"]').map((part) => ({ id: part.dataset.tId, state: part.dataset.tState, says: words(part), at: at(part), line: getComputedStyle(part).borderTopWidth,
        mark: all(part, "svg").map(at)[0] || null, presses: all(part, "button").map(press), box: all(part, "textarea").map((one) => ({ at: at(one), says: one.value, most: one.maxLength, held: one === document.activeElement }))[0] || null })),
      // What of the block scrolls by itself: nothing may, but the field a person types in.
      rooms: all(stage, "*").filter((el) => el.tagName !== "TEXTAREA" && /auto|scroll/.test(getComputedStyle(el).overflowY) && el.scrollHeight > el.clientHeight + 1).map((el) => el.className),
    };
  },
  // The parameters as an eye reads them, line by line: the words of each and, where it has one, the command's plate and its press.
  lines() {
    const at = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }; };
    return [...document.querySelectorAll('[data-t="machine-build-text"][data-t-id="params"] .model-text-line')].map((line) => {
      const code = line.querySelector('[data-t="machine-build-text-command"]'), plate = code?.parentElement, press = plate?.querySelector("button"), look = code && getComputedStyle(code);
      return { says: page.read(line), at: at(line), command: code && { text: code.textContent, rows: Math.round(code.getBoundingClientRect().height / parseFloat(look.lineHeight)),
        cut: code.scrollWidth > code.clientWidth + 1, end: look.textOverflow, at: at(plate), code: at(code), dark: getComputedStyle(plate).backgroundColor, press: { at: at(press), hover: press.title } } };
    });
  },
  // The words of a line as an eye reads them: a sign that takes no room is not read, and the room left before a number is a space.
  read(line) {
    const signs = [...line.querySelectorAll(".model-text-unseen")].map((el) => [el, el.textContent]);
    for (const [el] of signs) if (!el.getBoundingClientRect().width) el.textContent = el.nextElementSibling?.tagName === "B" ? "\u2009" : "";
    for (const [el] of signs) el.style.fontSize = "1px";
    const says = line.innerText.replace(/\s+/g, " ").trim();
    for (const [el, sign] of signs) { el.textContent = sign; el.style.fontSize = ""; }
    return says;
  },
  // Where the first piece of text with these words stands in the element: the letters', not their box's.
  letters(selector, words) {
    const walk = document.createTreeWalker(document.querySelector(selector), NodeFilter.SHOW_TEXT), range = document.createRange();
    for (let node = walk.nextNode(); node; node = walk.nextNode()) {
      const from = node.data.indexOf(words);
      if (from < 0) continue;
      range.setStart(node, from); range.setEnd(node, from + words.length);
      const r = range.getBoundingClientRect(), style = getComputedStyle(node.parentElement);
      return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, color: style.color, weight: Number(style.fontWeight), size: parseFloat(style.fontSize) };
    }
    return null;
  },
};
draw();
} catch (error) { window.problem = error.stack; }
</script>
"""


class MadeUp:
    """What the page is drawn of: models no person has, one of each kind the card meets, and their texts."""

    LONG = "Acme-Nemotron-3.5-Bolt-74B-A9B-24GB-GGUF"
    OTHER = "Tern-3.8-Flash-Next-UD-IQ3_XXS-Q8PLE-Basalt"
    SHORT = "Tern-35B-A3B-Basalt"

    @staticmethod
    def row(name, author="acme", quant="Q4", gb=17.6, window=262144, **meta):
        return {"kind": "model", "path": f"{name}/{author}/{quant}/{name}-{quant}.gguf", "sizeGb": gb, "ggufMeta": {"contextLength": window, **meta}}

    #: The other two fillings of the accepted picture beside SHORT (no text), OTHER (a comment) and LONG (all three): a description and parameters.
    TEXTS = "Tern-Coder-30B-A3B-Instruct-GGUF"
    #: What the picture does not show: files of two authors, of several works and sizes; nothing said; no folder, so no mark; not in the library.
    TWO, MANY, MUTE, LOOSE, GONE = "Tern-Coder-Next-GGUF", "Tern-Omni-GGUF", "tern-robot-3b", "tern-loose-Q4.gguf", "Tern-Gone-GGUF"

    NOTE = ("Tern Coder — небольшая модель для правки чужих программ. Устройство: 31,7B весов, из них 4,1B на один шаг, 12 этажей. "
            "Окно 256K (262 144). Отвечает сразу: вслух она не рассуждает никогда.")
    PARAMS = ("Источник: acme/Tern-Coder (карточка).\nСэмплинг: temperature 0.7, top_p 0.8.\nКонтекст: 262144 родной.\nРассуждения: только без них.")
    COMMENT = "Быстрая.\n\nЕщё читает картинки."

    #: A model whose parameters are long, as the ones people write: a command, a command inside a phrase, addresses, marks of a language in the words.
    WRITTEN = "Tern-Voice-24B-GGUF"
    COMMAND = ('llama-server --model "$BIRD" --mmproj "$EYES" --ctx-size 20480 --parallel 3 -ngl 777 --spec-type draft-feather --spec-draft-n-max 9'
               ' --cache-type-k q4_0 --cache-type-v q4_0  --temp 1.2 --top-p 0.65 --alias "tern; voice (a, b)" --flash-attn on --jinja')
    LINES = ("Источник: acme/Tern-Voice (карточка), гайд https://www.acme.test/docs/tern-voice.",
             "Сэмплинг: разговор и пение птиц — temperature=0.3, top_p 0.65; запись голоса — temperature 0.1.",
             f"Запуск (пример карточки, одна карта): {COMMAND} (для речи).",
             "Оригинал (не GGUF): нужен vllm новее 0.10, потом vllm serve acme/Tern-Voice --port 8000",
             'Рассуждения: chat_template_kwargs {"enable_thinking": True} либо False; слово <think> лишнее.',
             'Длинные списки она не читает <img src="x" onerror="window.hacked = 1"> совсем.',
             "Контекст: 32K токенов.")

    def __init__(self):
        self.rows = [self.row(self.WRITTEN), self.row(self.SHORT), self.row(self.LONG, gb=20.5), self.row(self.OTHER, "shore", gb=105.4), self.row(self.TEXTS, "acme", gb=17.3),
                     self.row(self.TWO, "tern", gb=42.2), self.row(self.TWO, "moss", "Q5", gb=46.2),
                     self.row(self.MANY, gb=1.1), self.row(self.MANY, quant="Q8", gb=4.7, window=4096, sttVariant="base"),
                     {**self.row("x", gb=3.0, window=None), "path": self.LOOSE}]
        #: A folder of a kind no engine here claims: it says neither its work nor its window, and nobody measured it.
        self.folders = [{"kind": "table", "path": self.MUTE, "runner": "nobody"}]
        self.notes = {"notes": {self.TEXTS: self.NOTE, self.LONG: self.NOTE, self.WRITTEN: "Tern Voice слышит речь: temperature 0.7 (https://acme.test/tern_(bird)). Второй адрес http://localhost:7860/."},
                      "params": {self.TEXTS: self.PARAMS, self.LONG: self.PARAMS, self.WRITTEN: "\n".join(self.LINES)},
                      "comments": {self.OTHER: self.COMMENT, self.LONG: "Пробую.", self.WRITTEN: "Запуск: llama-server -m a.gguf --port 1, разбор https://acme.test/x?a=1&b=2"}, "runners": [], "limits": {"note": 1000, "params": 4000, "comment": 1000}}
        self.ratings = {self.SHORT: 1, self.OTHER: 3}
        self.servers = [{"cellId": cell, "phase": "stopped", "status": "stopped", "engineId": "E1", "slotConfig": {"MODEL_FILE": path}}
                        for cell, path in (("c1", self.rows[2]["path"]), ("c2", f"{self.GONE}/acme/Q4/gone-Q4.gguf"))]

    def html(self):
        said = json.dumps(vars(self), ensure_ascii=False).replace("</", "<\\/")
        return f'<script type="application/json" id="made-up">{said}</script>'


class Page:
    """The page in Chrome: its window, its language and a person's hands."""

    def __init__(self, chrome, url):
        self.chrome, self.url = chrome, url

    def open(self, width=1432, height=900, lang="ru", touch=False, still=False):
        c = self.chrome
        c.open("about:blank")
        c.call("Emulation.setDeviceMetricsOverride", {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": touch})
        c.call("Emulation.setTouchEmulationEnabled", {"enabled": touch})
        c.call("Emulation.setEmulatedMedia", {"features": [{"name": "prefers-reduced-motion", "value": "reduce" if still else "no-preference"}]})
        self.mouse(1, 1)
        c.call("Page.navigate", {"url": self.url})
        for _ in range(200):
            if self.eval("!!window.problem || !!window.page?.words"):
                break
            time.sleep(.05)
        assert not self.eval("window.problem || ''"), self.eval("window.problem")
        if lang != "ru":
            self.eval(f"page.setLang('{lang}').then(page.draw)")
        return self

    def eval(self, script):
        return self.chrome.eval(script)

    def mouse(self, x, y, kind="mouseMoved", **more):
        self.chrome.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, **more})

    def middle(self, selector):
        return self.eval(f"(() => {{ const r = document.querySelector({json.dumps(selector)}).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }})()")

    def open_models(self):
        self.click("#machine-edge-models .edge-label")
        assert self.eval("""(async () => {
          const panel = document.querySelector('#machine-edge-models-panel');
          await Promise.all(panel.getAnimations().map(animation => animation.finished));
          return document.querySelector('#machine-edge-models').dataset.open === 'pinned' && getComputedStyle(panel).opacity === '1';
        })()"""), "the drawer is open before reading the rows"

    def over(self, selector):
        self.mouse(*self.middle(selector))

    def click(self, selector):
        self.eval(f"document.querySelector({json.dumps(selector)}).scrollIntoView({{ block: 'nearest' }})")
        x, y = self.middle(selector)
        self.mouse(x, y)
        self.mouse(x, y, "mousePressed", button="left", clickCount=1)
        self.mouse(x, y, "mouseReleased", button="left", clickCount=1)

    def tap(self, selector):
        """A finger on the element: brought into sight first, as a person scrolls to it, and the finger is on it, not beside it."""
        self.eval(f"document.querySelector({json.dumps(selector)}).scrollIntoView({{ block: 'nearest', inline: 'nearest' }})")
        x, y = self.middle(selector)
        assert self.eval(f"!!document.elementFromPoint({x}, {y})?.closest({json.dumps(selector)})"), ("the finger comes to it", selector, x, y)
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
        self.chrome.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})

    def swipe(self, selector, by):
        """A finger put on the element and drawn sideways; whether what it lies in has scrolled."""
        self.eval(f"document.querySelector({json.dumps(selector)}).scrollIntoView({{ block: 'nearest', inline: 'nearest' }})")
        x, y = self.middle(selector)
        for kind, at in (("touchStart", x), *(("touchMove", x + by * part / 6) for part in range(1, 7)), ("touchEnd", None)):
            self.chrome.call("Input.dispatchTouchEvent", {"type": kind, "touchPoints": [] if at is None else [{"x": at, "y": y}]})
            time.sleep(.02)
        return abs(self.middle(selector)[0] - x) > 5

    def key(self, key, code, shift=False):
        """A key pressed and let go, with Shift held or without. Enter comes with its character, as from a real keyboard: a button is pressed by that,
        not by the key alone."""
        text = {"text": "\r"} if key == "Enter" else {}
        for kind in ("keyDown", "keyUp"):
            self.chrome.call("Input.dispatchKeyEvent", {"type": kind, "key": key, "code": key, "windowsVirtualKeyCode": code, "modifiers": 8 if shift else 0, **(text if kind == "keyDown" else {})})

    def shot(self, file):
        file.write_bytes(base64.b64decode(self.chrome.call("Page.captureScreenshot")["data"]))


class Cases:
    """What the cases of the three steps share: the page and a model shown on it."""

    NODE = '[data-build-step="model"]'

    def __init__(self, page):
        self.page = page

    def show(self, name):
        self.page.eval(f"page.show({json.dumps(name)})")


class NameCases(Cases):
    """Step 1: the model's name at the left stands on one line, whole or cut by «…», and shows the rest of itself when a person points at it."""

    #: The words' own motion, read by its clock: where they stand `at` seconds after it began.
    MOVE = """(() => { const [motion] = page.node$("model").getAnimations({ subtree: true }).filter((one) => one instanceof CSSAnimation);
      if (!motion) return null;
      const { duration, iterations } = motion.effect.getTiming(), now = motion.currentTime;
      motion.pause();
      const at = (ms) => { motion.currentTime = ms; const { from, to } = page.words(); return { from, to }; };
      const path = Array.from({ length: 101 }, (_, i) => at(i * duration * 2 / 100 - (i === 100 ? .01 : 0)));
      motion.currentTime = now; motion.play();
      return { duration, endless: iterations === Infinity, path }; })()"""

    def words(self, step="model"):
        return self.page.eval(f"page.words('{step}')")

    def one_line(self, where, height=34):
        """Any name takes one line, as high as the steps beside it, over the whole width of the step."""
        for name in (MadeUp.SHORT, MadeUp.LONG):
            self.show(name)
            said = self.words()
            assert said["said"] == name and said["lines"] == 1, (where, "the name is on one line", said)
            assert round(said["height"]) == height, (where, "the step is as high as the others", said)
            assert abs(said["edge"]) < .6 and abs(said["from"]) < .6, (where, "the name begins under its caption, from its first letter", said)
            if said["text"] > said["room"]:
                assert said["end"] == "ellipsis", (where, "a name that does not fit ends with the sign", said)
        return said

    def desk(self):
        page = self.page.open()
        said = self.one_line("1432")
        assert said["text"] > said["room"] and said["right"] < 10, ("the name has the step's whole width while no mark stands there", said)
        # What another step says is a reason, and a reason is read whole: on two lines, as before.
        page.eval("page.node$('place').querySelector('strong').textContent = 'не помещается ни на одну из двух карт'")
        said = self.words("place")
        assert said["lines"] == 2 and round(said["height"]) == 50 and said["right"] > 30, ("another step keeps its two lines and the place of its mark", said)

    def moves(self):
        """Under the mouse and under Tab: to the last letter, a stop, and back, at one pace. Each hand is the first one on its page."""
        for hand in ("mouse", "Tab"):
            page = self.page.open()
            self.show(MadeUp.LONG)
            rest = self.words()
            if hand == "mouse":
                page.over(self.NODE)
            else:
                self.tab()
            time.sleep(.1)
            move = page.eval(self.MOVE)
            assert move and move["endless"], (hand, "the name travels while it is pointed at", move)
            ways = [round(one["from"], 1) for one in move["path"]]
            far = round(rest["room"] - rest["text"], 1)
            assert abs(ways[0]) < .1 and abs(ways[-1]) < .1 and abs(min(ways) - far) < .6, (hand, "from its first letter to its last and back", far, ways)
            assert abs(min(one["to"] for one in move["path"])) < .6, (hand, "the last letter comes to the edge of its room", move["path"])
            step = move["duration"] * 2 / 100 / 1000
            pace = [abs(b - a) / step for a, b in zip(ways, ways[1:])]
            assert max(pace) < 56 and sorted(pace)[len(pace) // 2] > 44, (hand, "50 px a second", pace)
            stands = sum(1 for way in ways if abs(way - far) < .6) * step
            assert .5 < stands < 1.5, (hand, "it stands at its last letter for a person to read", stands)
            if hand == "mouse":
                page.mouse(1, 1)
            else:
                page.key("Tab", 9)
            time.sleep(.1)
            assert page.eval(self.MOVE) is None and self.words() == rest, (hand, "left, the name is at rest with its sign", self.words(), rest)

    def fits(self):
        page = self.page.open()
        self.show(MadeUp.SHORT)
        page.over(self.NODE)
        time.sleep(.1)
        assert page.eval(self.MOVE) is None, "a name that fits stands still"

    def still(self):
        page = self.page.open(still=True)
        self.show(MadeUp.LONG)
        rest = self.words()
        page.over(self.NODE)
        time.sleep(.1)
        assert page.eval(self.MOVE) is None and self.words() == rest, ("with less motion asked for the name does not move", self.words())
        assert MadeUp.LONG in page.eval("page.node$('model').title"), "its hover says it whole"

    def survives(self):
        """A model that starts writes the path again every second: the name under the hand goes on from where it was."""
        page = self.page.open()
        page.eval("page.inspect('c1', 'model')")
        for hand in ("mouse", "Tab"):
            for write in ("patch", "draw"):
                page.mouse(1, 1)
                page.eval("document.activeElement.blur()")
                time.sleep(.05)
                if hand == "mouse":
                    page.over(self.NODE)
                else:
                    self.tab()
                ways, written = page.eval("""(async () => {
                  const ways = [], began = performance.now();
                  let next = 500, turn = 0, written = 0, path = document.querySelector(".launch-path");
                  while (performance.now() - began < 1500) {
                    const frame = await new Promise(requestAnimationFrame);
                    ways.push([frame / 1000, Math.round(page.words().from * 10) / 10]);
                    if (performance.now() - began < next) continue;
                    next += 250; turn += 1;
                    // A report of the start: the state line of the path says another phase.
                    Object.assign(page.node.servers[0], { phase: turn % 2 ? "loading" : "starting", status: "starting" });
                    await new Promise((done) => setTimeout(() => { page.WRITE(); done(); }));
                    if (!path.isConnected) { written += 1; path = document.querySelector(".launch-path"); }
                  }
                  return [ways, written]; })()""".replace("WRITE", write))
                # A step is judged by its time: a busy computer draws fewer frames.
                jumps = [(at, round(b - a, 1), round(until - since, 3)) for at, ((since, a), (until, b)) in enumerate(zip(ways, ways[1:])) if abs(b - a) > 50 * (until - since) + 3]
                assert written > 2, (hand, write, "the path was written again under the hand", written)
                assert min(way for _, way in ways) < -20 and not jumps, (hand, write, "the name went on from where it was", jumps, ways)
        # Left by the keyboard and pointed at again, it sets out from its first letter, wherever the last report found it.
        page.eval("document.activeElement.blur()")
        time.sleep(.05)
        page.over(self.NODE)
        time.sleep(.05)
        assert self.words()["from"] > -1, ("a hand that comes back reads the name from its first letter", self.words())

    def another(self):
        """Another model picked under the resting hand is another name: read from its first letter."""
        page = self.page.open()
        self.show(MadeUp.LONG)
        page.over(self.NODE)
        time.sleep(.8)
        far = self.words()["from"]
        self.show(MadeUp.OTHER)
        time.sleep(.05)
        said = self.words()
        assert far < -20 and said["said"] == MadeUp.OTHER and abs(said["from"]) < 1, ("another name sets out from its first letter", far, said)
        time.sleep(.5)
        assert self.words()["from"] < -5, ("and travels", self.words())

    def tab(self):
        """The keyboard comes to the step by Tab, from what stands before it in the path."""
        self.page.eval("(() => { const before = document.querySelector('.launch-path-phase'); before.tabIndex = 0; before.focus(); })()")
        self.page.key("Tab", 9)
        assert self.page.eval("document.activeElement === page.node$('model')"), "Tab came to the step"

    def tongues(self):
        for lang in ("en", "de", "es", "zh", "ar"):
            self.page.open(lang=lang)
            self.one_line(lang)

    def phone(self):
        page = self.page.open(393, 852, touch=True)
        self.show(MadeUp.LONG)
        said = self.words()
        assert said["lines"] == 1 and said["text"] > said["room"] and said["end"] == "ellipsis", ("a phone's strip says the name on one line", said)
        assert page.eval("document.documentElement.scrollWidth <= innerWidth"), "the page does not scroll sideways"
        # A finger has no hover: its tap on the step is the pointing, and a tap elsewhere ends it. The tap that brings the step's block writes the
        # path again, and so does every report of a model that starts: neither ends the pointing, nor begins it anew once it is over.
        def moving():
            time.sleep(.1)
            return page.eval(self.MOVE)
        for shown in ("engine", "model"):
            page.eval(f"(page.build.step = '{shown}', page.draw())")
            page.tap(self.NODE)
            move = moving()
            assert page.eval("page.build.step") == "model", (shown, "a tap shows the step's block")
            assert move and abs(min(one["to"] for one in move["path"])) < .6, (shown, "a tap shows the rest of the name", move)
            page.tap(self.NODE)   # and once more, on a step that has the keyboard already
            page.eval("page.draw()")
            assert moving(), (shown, "written again, the name goes on")
            page.tap('[data-t="machine-build-phase"]')
            assert moving() is None, (shown, "a tap elsewhere puts it at rest")
            page.eval("page.draw()")
            assert moving() is None, (shown, "at rest it stays, written again")
        assert page.swipe(self.NODE, -90) and moving() is None, "a finger that scrolls the path points at nothing"

    def pressed(self):
        """A step pressed by the mouse keeps the keyboard, and the mouse goes on: the name is at rest, however often the path is written again."""
        page = self.page.open()
        self.show(MadeUp.LONG)
        page.eval("(page.build.step = 'engine', page.draw())")
        page.click(self.NODE)
        page.mouse(1, 1)
        for write in ("page.draw()", "0"):
            page.eval(write)
            time.sleep(.1)
            assert page.eval("page.build.step === 'model' && document.activeElement === page.node$('model')"), "the press shows the step and keeps the keyboard"
            assert page.eval(self.MOVE) is None and abs(self.words()["from"]) < .6, ("nobody points at the name: it stands still", self.words())


class CardCases(Cases):
    """Step 2: a row of facts over the texts, and the three texts one under another in one card."""

    FACTS = ("АВТОР", "ТИП", "КОНТЕКСТ", "РАЗМЕР")
    PARTS = ("note", "params", "comment")
    #: The words of the block in Russian: a part's name, what an empty one says.
    NAMES = {"note": ("Описание", "не добавлено"), "params": ("Параметры", "не добавлены"), "comment": ("Комментарий", "не добавлен")}

    def block(self):
        return self.page.eval("page.block()")

    @staticmethod
    def part(block, name):
        return next(one for one in block["parts"] if one["id"] == name)

    @staticmethod
    def hook(kind, name):
        return f'[data-t="machine-build-text-{kind}"][data-t-id="{name}"]'

    def facts(self):
        """The captions with their values under them; what nobody can say is not there; the words are those of the model's row in the list."""
        page = self.page.open()
        full = lambda *whose: ", ".join(f"{who}/{name}" for who, name in whose)  # noqa: E731
        said = {
            MadeUp.SHORT: ("acme", full(("acme", MadeUp.SHORT)), "LLM", "262k", "17,6 ГиБ"),
            MadeUp.TWO: ("tern, moss", full(("tern", MadeUp.TWO), ("moss", MadeUp.TWO)), "LLM", "262k", "42,2–46,2 ГиБ"),
            MadeUp.MANY: ("acme", full(("acme", MadeUp.MANY)), "LLM, речь → текст", "4.1k – 262k", "1,1–4,7 ГиБ"),
            MadeUp.MUTE: (None, None, "неизвестно", "—", "?"),
            MadeUp.LOOSE: (None, None, "LLM", "не известен", "3,0 ГиБ"),
        }
        for name, (author, whole, *rest) in said.items():
            self.show(name)
            got = self.block()
            want = list(zip(self.FACTS, (author, *rest))) if author else list(zip(self.FACTS[1:], rest))
            assert [(one["name"], one["says"]) for one in got["facts"]] == want, (name, "the facts of the model", got["facts"])
            assert not author or got["facts"][0]["hover"] == whole, (name, "the author's hover has the full names", got["facts"][0])
            for one in got["facts"]:
                assert one["value"]["top"] >= one["at"]["bottom"] - 1 and abs(one["value"]["left"] - one["at"]["left"]) < .6, (name, "a value stands under its caption", one)
            assert len({round(one["at"]["top"]) for one in got["facts"]}) == 1, (name, "the facts stand in one row", got["facts"])
        # The words are the list's own: read off the model's row with the drawer open.
        page.open_models()
        for name in said:
            row = page.eval(f"""(() => {{ const row = [...document.querySelectorAll("[data-machine-model]")].find((one) => one.dataset.machineModel === {json.dumps(name)});
              return ["job", "context", "sizes"].map((what) => row.querySelector(".machine-model-" + what).innerText.replace(/\\s+/g, " ").trim()); }})()""")
            assert row == list(said[name][2:]), (name, "the block and the list say one thing of the model", row)
        # A saved assembly of a model the library does not hold: its author is known by its path, its size by nobody.
        page.eval("page.inspect('c2', 'model')")
        got = self.block()
        assert [(one["name"], one["says"]) for one in got["facts"]] == list(zip(self.FACTS, ("acme", "неизвестно", "—", "нет в библиотеке"))), got["facts"]
        assert len(got["rating"]) == 2, "its row of the list has the mark's two presses, and so has the block"

    def links(self):
        page = self.page.open()
        self.show(MadeUp.SHORT)
        got = self.block()
        assert [(one["says"], one["href"], one["target"], one["rel"], one["mark"]) for one in got["links"]] == [
            ("На /models", f"/models?q={MadeUp.SHORT}", "_blank", "noopener", True),
            ("На Hugging Face", f"/hf?q=acme%2F{MadeUp.SHORT}", "_blank", "noopener", True)], got["links"]
        assert abs(got["links"][-1]["at"]["right"] - got["stage"]["to"]) < 1, ("the links stand at the row's end", got["links"], got["stage"])
        assert got["facts"][0]["at"]["top"] < got["links"][0]["at"]["top"] < got["facts"][0]["value"]["bottom"], ("in the row of the facts", got["links"])

    def one_card(self):
        """The four fillings of the accepted picture: three parts one under another in one card, a thin line between them, a written one with its
        name over its text and the pencil by the name, an empty one a single line."""
        page = self.page.open()
        for name, written in ((MadeUp.SHORT, ()), (MadeUp.OTHER, ("comment",)), (MadeUp.TEXTS, ("note", "params")), (MadeUp.LONG, self.PARTS)):
            self.show(name)
            got = self.block()
            assert [(one["id"], one["state"]) for one in got["parts"]] == [(one, "said" if one in written else "empty") for one in self.PARTS], (name, got["parts"])
            card, stage = got["card"], got["stage"]
            assert abs(card["left"] - stage["from"]) < 1 and abs(card["right"] - stage["to"]) < 1, (name, "one card over the whole width", card, stage)
            for at, part in enumerate(got["parts"]):
                here, (word, none) = part["at"], self.NAMES[part["id"]]
                assert abs(here["left"] - card["left"]) <= 1 and abs(here["right"] - card["right"]) <= 1, (name, part["id"], "no column beside another", here, card)
                if at:
                    assert abs(here["top"] - got["parts"][at - 1]["at"]["bottom"]) < .6 and part["line"] == "1px", (name, part["id"], "parted by a thin line", part)
                caption = page.eval(f"""page.letters('[data-t="machine-build-text"][data-t-id="{part['id']}"]', {json.dumps(word)})""")
                assert part["mark"] and part["mark"]["right"] <= caption["left"] and part["mark"]["top"] < caption["bottom"], (name, part["id"], "its mark is before its name", part["mark"], caption)
                press, = part["presses"]
                beside = press["at"]["top"] < caption["bottom"] and press["at"]["bottom"] > caption["top"]
                if part["state"] == "empty":
                    assert part["says"] == f"{word} {none} Добавить" and here["bottom"] - here["top"] < 48, (name, part["id"], "an empty text is one line", part)
                    words = page.eval(f"""page.letters('[data-t="machine-build-text"][data-t-id="{part['id']}"]', {json.dumps(none)})""")
                    assert beside and 0 < press["at"]["left"] - words["right"] < 32, (name, part["id"], "«Добавить» is by the words", press, words)
                    assert press["named"] == f"{word}: Добавить", (name, part["id"], "a screen reader hears which text is added", press)
                else:
                    # The colon after a parameter's name is a separate text node, kept only for copying (#772).
                    start = part["says"].removeprefix(word).split()[0].removesuffix(":")
                    first = page.eval(f"""page.letters('[data-t="machine-build-text"][data-t-id="{part['id']}"] .stage-part-body', {json.dumps(start)})""")
                    assert first and first["top"] >= caption["bottom"] - 2, (name, part["id"], "the name stands over the text", caption, first)
                    assert beside and 0 < press["at"]["left"] - caption["right"] < 24, (name, part["id"], "the pencil is by the name", press, caption)
                    assert press["named"] == press["hover"] == f"{word}: изменить", (name, part["id"], "the pencil says what it changes", press)

    def rooms(self):
        """The whole block scrolls and nothing in it does; its height is one whatever it holds, and the page under it does not move."""
        page = self.page.open(1432, 560)
        page.eval(f"Object.assign(page.made.notes.notes, {{ {json.dumps(MadeUp.LONG)}: 'слово '.repeat(160) }}); page.made.notes.params[{json.dumps(MadeUp.LONG)}] = Array(4).fill('строка '.repeat(90)).join('\\n')")
        high = set()
        for name in (MadeUp.SHORT, MadeUp.OTHER, MadeUp.TEXTS, MadeUp.LONG):
            self.show(name)
            got = self.block()
            high.add(round(got["stage"]["bottom"] - got["stage"]["top"]))
            assert got["rooms"] == [] and got["stage"]["spread"] <= got["stage"]["wide"], (name, "no text scrolls by itself, and nothing sideways", got["rooms"], got["stage"])
        assert got["stage"]["holds"] > got["stage"]["high"] + 200 and len(high) == 1, ("a long text is scrolled with the block, whose height stays", got["stage"], high)
        x, y = page.middle('[data-t="machine-build-texts"]')
        page.chrome.call("Input.dispatchMouseEvent", {"type": "mouseWheel", "x": got["stage"]["left"] + 200, "y": got["stage"]["top"] + 60, "deltaX": 0, "deltaY": 160})
        time.sleep(.3)
        assert self.block()["stage"]["scrolled"] > 100 and page.eval("scrollY") == 0, ("the wheel over a text scrolls the block", self.block()["stage"])
        page.eval("page.node.servers[0].status = 'x'; page.draw()")
        assert self.block()["stage"]["scrolled"] > 100, "and a drawing of the page leaves it where it was"

    def rating(self):
        """The mark of the list, in the block: the same look and count, and a press on either moves both."""
        page = self.page.open()
        name = MadeUp.OTHER

        def mark():
            return [page.eval(f"""(() => {{ const box = document.querySelector('{room} [data-model-rate-box]'), count = box.querySelector("[data-t='model-mark-count']");
              return [...box.querySelectorAll("button")].map((one) => one.getAttribute("aria-pressed")).join() + " " + (count.hidden ? "" : count.textContent); }})()""")
                    for room in ('[data-t="machine-build-model"]', f'[data-machine-model="{name}"]')]

        self.show(name)
        got = self.block()
        assert mark() == ["true,false ×3"] * 2 and got["count"] == "×3", ("the block shows the list's mark", mark(), got["count"])
        assert [one["named"] for one in got["rating"]] == ["Модель нравится", "Модель не нравится"], ("a screen reader hears both", got["rating"])
        assert got["facts"][-1]["value"]["right"] < got["rating"][0]["at"]["left"] < got["links"][0]["at"]["left"], ("after the facts", got["rating"])
        page.click('[data-t="machine-build-rate"][data-t-id$=":like"]')
        assert mark() == ["true,false ×4"] * 2, ("a press in the block moves the list's row too", mark())
        page.eval("page.draw()")
        assert mark() == ["true,false ×4"] * 2, ("and a drawing keeps it", mark())
        page.open_models()
        page.click(f'[data-machine-model="{name}"] [data-model-rate="dislike"]')
        assert mark() == ["true,false ×3"] * 2 and page.eval("page.models.picked") == name, ("a press in the list moves the block's, and picks nothing", mark())
        page.eval("page.refuses = 'the controller said no'")
        page.click(f'[data-machine-model="{name}"] [data-model-rate="dislike"]')
        assert mark() == ["true,false ×3"] * 2 and page.eval("page.said.at(-1)") == "the controller said no", ("a refusal puts both back and is said", mark())
        page.eval("page.refuses = ''")
        self.show(MadeUp.LOOSE)
        assert not self.block()["rating"], "a model with no mark in the list has none in the block"

    def writes(self):
        """Each of the three texts, empty and written: the field stands in the text's place, keeps what is typed, saves, is let go, is refused."""
        limits = {"note": 1000, "params": 4000, "comment": 1000}
        for name, kept in ((MadeUp.SHORT, {}), (MadeUp.LONG, {"note": MadeUp.NOTE, "params": MadeUp.PARAMS, "comment": "Пробую."})):
            page = self.page.open()
            self.show(name)
            for part, (word, _) in self.NAMES.items():
                was, start = self.part(self.block(), part), "edit" if kept else "add"
                assert [one["hook"] for one in was["presses"]] == [f"machine-build-text-{start}"], (name, part, was["presses"])
                page.click(self.hook(start, part))
                now = self.part(self.block(), part)
                box = now["box"]
                assert now["state"] == "editing" and box and box["held"] and box["says"] == kept.get(part, ""), (name, part, "the field has the keyboard and the words kept", now)
                assert now["says"].startswith(word) and [one["says"] for one in now["presses"]] == ["Сохранить", "Отмена"], (name, part, "its two presses alone", now["says"], now["presses"])
                assert abs(now["at"]["top"] - was["at"]["top"]) < 1 and now["at"]["top"] + 20 < box["at"]["top"] < now["at"]["top"] + 48 and box["at"]["right"] <= now["at"]["right"], (name, part, "in the place of the text", was["at"], now["at"], box["at"])
                # As many characters as the controller keeps, and no more.
                assert box["most"] == limits[part], (name, part, box["most"])
                page.eval("document.activeElement.select()")
                page.chrome.call("Input.insertText", {"text": "я" * (limits[part] + 5)})
                assert len(self.part(self.block(), part)["box"]["says"]) == limits[part], (name, part, "the field takes no more than is kept")
                page.eval("document.activeElement.select()")
                page.chrome.call("Input.insertText", {"text": "Новые слова <b>"})
                page.eval("document.activeElement.setSelectionRange(5, 5)")
                for write in ("page.draw()", "(page.node.servers[1].status = 'x' + Math.random(), page.build.warnings = {}, page.patch())", "page.models.readTexts()"):
                    page.eval(write)
                    after = self.part(self.block(), part)["box"]
                    assert after and after["held"] and after["says"] == "Новые слова <b>" and page.eval("document.activeElement.selectionStart") == 5, (name, part, write, "nothing typed is lost", after)
                page.click(self.hook("cancel", part))
                back = self.part(self.block(), part)
                assert (back["state"], back["says"]) == (was["state"], was["says"]) and not page.eval("page.sent.length"), (name, part, "let go, the text is as it was", back)
                assert page.eval("document.activeElement.dataset.t") == f"machine-build-text-{start}", (name, part, "the keyboard goes back to the press that opened the field")
            # Refused: the reason is said, the words wait in the field. Then kept: the text is what the controller answered.
            for part, (word, _) in self.NAMES.items():
                page.click(self.hook("edit" if kept else "add", part))
                page.eval("document.activeElement.select()")
                page.chrome.call("Input.insertText", {"text": f"Мой текст {part} <b>  "})
                page.eval("page.refuses = 'слишком длинно'; page.sent.length = 0")
                page.click(self.hook("save", part))
                held = self.part(self.block(), part)
                assert page.eval("page.said.at(-1)") == "слишком длинно" and held["state"] == "editing" and held["box"]["says"] == f"Мой текст {part} <b>  ", (name, part, "refused, the words stay", held)
                page.eval("page.refuses = ''; page.slow = true")
                page.click(self.hook("save", part))
                held = self.part(self.block(), part)
                assert held["state"] == "saving" and held["presses"][0]["shut"] and held["box"], (name, part, "on its way it is not sent twice", held)
                page.eval("page.slow = false; page.answer()")
                kept_now = self.part(self.block(), part)
                assert (kept_now["state"], kept_now["says"]) == ("said", f"{word} Мой текст {part} <b>") and page.eval("page.said.at(-1)") == "Сохранено", (name, part, kept_now, page.eval("page.said.at(-1)"))
                assert page.eval("page.sent.at(-1)") == {"model": name, "field": part, "note": f"Мой текст {part} <b>  "}, (name, part, page.eval("page.sent"))
                assert page.eval("document.activeElement.dataset.t") == "machine-build-text-edit" and page.eval("document.activeElement.dataset.tId") == part, (name, part, "and the keyboard is on its pencil")
            # Emptied, a text is not there: one line again, the keyboard on the press that adds it.
            page.click(self.hook("edit", "comment"))
            page.eval("document.activeElement.select()")
            page.key("Backspace", 8)
            page.click(self.hook("save", "comment"))
            gone = self.part(self.block(), "comment")
            assert gone["says"] == "Комментарий не добавлен Добавить" and page.eval("document.activeElement.dataset.t") == "machine-build-text-add", (name, "emptied", gone)

    def unread(self):
        """A text still read, or not read: the part says so, as before, and offers nothing to press."""
        for flag, words in (("silent", "Читаем описание модели…"), ("failing", "Не удалось прочитать описание модели.")):
            page = self.page.open()
            page.eval(f"page.{flag} = true")
            page.eval(f"page.show({json.dumps(MadeUp.LONG)}, {'false' if flag == 'silent' else 'true'})")
            got = self.block()
            state = {"silent": "reading", "failing": "unread"}[flag]
            assert [(one["state"], one["says"], one["presses"]) for one in got["parts"]] == [(state, f"{self.NAMES[one][0]} {words}", []) for one in self.PARTS], (flag, got["parts"])
            assert all(one["at"]["bottom"] - one["at"]["top"] < 48 for one in got["parts"]), (flag, "each is one line", got["parts"])

    def keys(self):
        """The keyboard goes through the block by Tab in the order an eye reads it, and a drawing of the page leaves it where it is."""
        page = self.page.open()
        self.show(MadeUp.TEXTS)
        page.eval("page.node$('model').focus()")
        page.eval("(() => { const stage = document.querySelector('[data-build-stage]'); stage.tabIndex = -1; stage.focus(); })()")
        want = [("machine-build-rate", f"{MadeUp.TEXTS}:like"), ("machine-build-rate", f"{MadeUp.TEXTS}:dislike"), ("machine-model-jump-models", MadeUp.TEXTS), ("machine-model-jump-hf", MadeUp.TEXTS),
                ("machine-build-text-edit", "note"), ("machine-build-text-edit", "params"), ("machine-build-text-add", "comment")]
        for hook in want:
            page.key("Tab", 9)
            here = "[document.activeElement.dataset.t, document.activeElement.dataset.tId]"
            assert tuple(page.eval(here)) == hook, ("Tab", page.eval(here), hook)
            assert page.eval("parseFloat(getComputedStyle(document.activeElement).outlineWidth)") >= 1, (hook, "the press with the keyboard has a ring")
            for write in ("page.draw()", f"(page.made.notes.notes[{json.dumps(MadeUp.TEXTS)}] += ' Ещё.', page.models.readTexts())"):
                page.eval(write)
                assert tuple(page.eval(here)) == hook, (write, "the keyboard stays", page.eval(here), hook)
        page.key("Enter", 13)
        assert self.part(self.block(), "comment")["box"]["held"], "Enter on «Добавить» opens the field"

    def tongues(self):
        """Every language: no word is cut or runs out, and none is a key of the dictionary."""
        for lang in ("en", "de", "es", "zh", "ar"):
            page = self.page.open(1024, 768, lang=lang)
            for name in (MadeUp.SHORT, MadeUp.LONG):
                self.show(name)
                got = self.block()
                assert len(got["facts"]) == 4 and got["stage"]["spread"] <= got["stage"]["wide"] and not got["rooms"], (lang, name, got["stage"], got["facts"])
                assert not re.search(r"\b[a-z]{3,}[A-Z][a-z]", " ".join([one["name"] + one["says"] for one in got["facts"]] + ([one["says"] for one in got["parts"]] if name == MadeUp.SHORT else []))), (lang, name, got["facts"], got["parts"])
            assert all(one["at"]["bottom"] - one["at"]["top"] > 48 for one in got["parts"]), (lang, "a written text is under its name", got["parts"])

    def phone(self):
        page, high = self.page.open(393, 852, touch=True), set()
        for name in (MadeUp.SHORT, MadeUp.LONG, MadeUp.TWO):
            self.show(name)
            got = self.block()
            high.add(round(got["stage"]["bottom"] - got["stage"]["top"]))
            assert got["rooms"] == [] and len(high) == 1, (name, "the block alone scrolls, and its height is one whatever it holds", got["rooms"], high)
            room = page.eval("(() => { const block = document.querySelector('.machine-build'), { left, right } = block.getBoundingClientRect(); return [left, right - parseFloat(getComputedStyle(block).paddingRight), right]; })()")
            assert room[0] < 20 and room[2] > 373 and abs(got["stage"]["left"] - room[0]) < 1 and abs(got["stage"]["right"] - room[1]) < 1, (name, "the block is as wide as the screen, but for the drawers' tabs at its edge", room, got["stage"])
            assert got["stage"]["spread"] <= got["stage"]["wide"], (name, "nothing in it scrolls sideways", got["stage"])
            assert abs(got["card"]["left"] - got["stage"]["from"]) < 1 and abs(got["card"]["right"] - got["stage"]["to"]) < 1, (name, "so has the card", got["card"], got["stage"])
            assert page.eval("document.documentElement.scrollWidth <= innerWidth"), (name, "the page does not scroll sideways")
            if name == MadeUp.LONG:
                first = page.eval("""page.letters('[data-t="machine-build-text"][data-t-id="note"] .stage-part-body', 'Tern')""")
                assert first["left"] - got["card"]["left"] < 20, (name, "a text begins at the card's edge, not under its name", first, got["card"])
        page.eval(f"document.querySelector('{self.hook('edit', 'comment')}')?.scrollIntoView({{ block: 'center' }})")
        self.show(MadeUp.SHORT)
        page.eval(f"document.querySelector('{self.hook('add', 'comment')}').scrollIntoView({{ block: 'center' }})")
        page.tap(self.hook("add", "comment"))
        time.sleep(.1)
        assert self.part(self.block(), "comment")["box"]["held"], "a tap on «Добавить» opens the field"


class TextCases(Cases):
    """Step 3: the lines of the parameters — a name, its numbers, its command — and the text shortened to its first lines."""

    PART = '[data-t="machine-build-text"][data-t-id="{}"]'
    MORE, COPY = '[data-t="machine-build-text-more"]', '[data-t="machine-build-text-copy"]'

    def lines(self):
        return self.page.eval("page.lines()")

    def says(self, part="params"):
        return self.page.eval(f"document.querySelector('{self.PART.format(part)} .stage-part-body').innerText")

    def letters(self, words, part="params"):
        return self.page.eval(f"page.letters('{self.PART.format(part)}', {json.dumps(words)})")

    def look(self, words, what="backgroundColor"):
        """A look of the innermost element that holds these words."""
        return self.page.eval(f"""(() => {{ const all = [...document.querySelectorAll('{self.PART.format("params")} *')].filter((el) => el.textContent.includes({json.dumps(words)}));
          return getComputedStyle(all.at(-1))[{json.dumps(what)}]; }})()""")

    @staticmethod
    def words(text):
        """What is read of a text: its words and numbers in their order. The beginning of an address (`https://www.`) is in its hover alone."""
        return re.findall(r"\w+", re.sub(r"https?://(?:www\.)?", "", text))

    def buttons(self):
        """The presses as a screen reader hears them: Chrome's own tree of names."""
        self.page.chrome.call("Accessibility.enable")
        nodes = self.page.chrome.call("Accessibility.getFullAXTree")["nodes"]
        return {one["name"]["value"]: {prop["name"]: prop["value"].get("value") for prop in one.get("properties", [])} for one in nodes
                if one.get("role", {}).get("value") == "button" and not one.get("ignored")}

    def marks(self):
        """A line of the shortened text: the name bold, the explanation quiet, a number with its name on a plate where the text has it."""
        page = self.page.open()
        self.show(MadeUp.WRITTEN)
        name, note, value, muted = self.letters("Запуск"), self.letters("пример карточки, одна карта"), self.letters("разговор и пение"), page.eval("getComputedStyle(document.querySelector('.stage-facts dt')).color")
        assert name["weight"] >= 600 > value["weight"] and name["color"] != value["color"], ("the name stands out of the line", name, value)
        assert note["color"] == muted != value["color"] and note["weight"] < 600 and note["size"] < name["size"], ("the explanation is quiet", note, muted)
        assert name["right"] < note["left"] and abs(note["top"] - name["top"]) < 6, ("it stands by the name", name, note)
        got = self.lines()
        assert got[0]["says"] == "Источник acme/Tern-Voice (карточка), гайд acme.test/docs/tern-voice.", ("neither the colon nor the scheme is drawn", got[0])
        assert got[1]["says"] == "Сэмплинг разговор и пение птиц — temperature 0.3 top_p 0.65; запись голоса — temperature 0.1", ("the numbers stand where the text has them", got[1])
        first, second = self.letters("0.3"), self.letters("0.65")
        assert first["weight"] >= 600 and self.look("temperature=0.3") not in ("rgba(0, 0, 0, 0)", self.look("Сэмплинг")) and "mono" in self.look("temperature=0.3", "fontFamily").lower(), ("a number is on a plate of its own", first, self.look("temperature=0.3"))
        assert first["right"] + 6 < self.letters("top_p")["left"] < second["left"], ("two plates do not touch", first, second)

    def taken(self):
        """A line taken with the mouse is the text that is kept: the signs the eye is spared are in it, and take no room on the screen (#772)."""
        page = self.page.open()
        self.show(MadeUp.WRITTEN)
        at = self.letters("разговор")
        for count in (1, 2, 3):
            for kind in ("mousePressed", "mouseReleased"):
                page.mouse(at["left"] + 9, (at["top"] + at["bottom"]) / 2, kind, button="left", buttons=1 if kind == "mousePressed" else 0, clickCount=count)
        assert page.eval("getSelection().toString().trim()") == MadeUp.LINES[1], ("three clicks take the line letter for letter", page.eval("getSelection().toString()"))
        name, number, other, beside = self.letters("temperature"), self.letters("0.3"), self.letters("top_p"), self.letters("0.65")
        gaps = [number["left"] - name["right"], beside["left"] - other["right"]]
        assert abs(gaps[0] - gaps[1]) < 1 and gaps[1] > 4, ("a number after «=» stands as far off as one after a space", gaps)

    def command(self):
        """The command a value begins with: a dark plate over the line's whole width, its press at the right, what is said of it under it — and the
        press gives the command letter for letter, cut on the screen or not."""
        page = self.page.open()
        self.show(MadeUp.WRITTEN)
        for whole in (False, True):
            if whole:
                page.click(self.MORE)
            line = self.lines()[2]
            plate = line["command"]
            assert plate and plate["text"] == MadeUp.COMMAND, ("the plate holds the command as it is kept", line)
            assert (plate["cut"], plate["rows"] > 1) == (not whole, whole) and (whole or plate["end"] == "ellipsis"), ("one line cut by the sign, or all of it", whole, plate)
            sums = [sum(int(n) for n in re.findall(r"\d+", color)[:3]) for color in (plate["dark"], page.eval("getComputedStyle(document.querySelector('.stage-card')).backgroundColor"))]
            assert sums[0] < sums[1] - 6, ("the plate is darker than the card", sums)
            press = plate["press"]["at"]
            assert plate["code"]["right"] <= press["left"] + 1 and 0 <= plate["at"]["right"] - press["right"] < 14 and press["right"] - press["left"] >= 24, ("the press is at the plate's right end, over no letter", plate)
            after = self.letters("(для речи)")
            assert after["top"] >= plate["at"]["bottom"] - 1 and self.letters("Запуск")["bottom"] <= plate["at"]["top"] + 1, ("the name over the plate, what is said after the command under it", after, plate["at"])
            assert plate["press"]["hover"] == "Запуск: Скопировать команду" in self.buttons(), ("the press is named", plate["press"], self.buttons())
            for secure in ("true", "false"):
                page.eval(f"page.clipboard({secure}); page.said.length = page.copied.length = 0; document.activeElement.blur()")
                page.click(self.COPY)
                time.sleep(.05)
                assert page.eval("page.copied") == [MadeUp.COMMAND] and page.eval("page.said") == ["Скопировано"], (whole, secure, "the whole command is copied, and it is said", page.eval("page.copied"), page.eval("page.said"))
                assert page.eval("document.activeElement.dataset.t") == "machine-build-text-copy", (secure, "the keyboard stays on the press", page.eval("document.activeElement.outerHTML.slice(0, 90)"))
        got = self.lines()
        assert [bool(one["command"]) for one in got] == [False, False, True, False, False, False, False], ("a command inside a phrase is a part of it", got)
        assert "vllm serve acme/Tern-Voice --port 8000" in got[3]["says"], got[3]
        # Refused by the browser: it is said.
        page.eval("page.clipboard(false); document.execCommand = () => false")
        page.click(self.COPY)
        time.sleep(.05)
        assert page.eval("page.said.at(-1)") == "Не скопировалось", page.eval("page.said")

    def fold(self):
        """More than four lines are three and a press; what was opened stays open for that model until it is folded."""
        page = self.page.open()
        self.show(MadeUp.WRITTEN)
        shown = [one["says"] for one in self.lines()]
        assert len(shown) == 3 and "Показать ещё 4 строки" in self.says(), ("three lines and how many more", shown, self.says())
        assert self.buttons()["Показать ещё 4 строки"].get("expanded") is False, ("a screen reader hears that it opens", self.buttons())
        last = self.letters("Показать ещё")
        assert last["top"] >= self.lines()[-1]["at"]["bottom"] - 1 and abs(last["left"] - self.lines()[-1]["at"]["left"]) < 2, ("the press is under the lines, at their edge", last)
        page.click(self.MORE)
        got = self.lines()
        assert len(got) == 7 and [one["says"] for one in got[:3]] == shown and "Показать" not in self.says(), ("all the lines", got)
        assert self.words(self.says().replace("Свернуть", "")) == self.words("\n".join(MadeUp.LINES)), ("the words and the numbers in the order they are kept in", self.says())
        assert self.buttons()["Свернуть"].get("expanded") is True and page.eval("document.activeElement.dataset.t") == "machine-build-text-more", ("the press folds it again, the keyboard on it", self.buttons())
        assert page.eval("window.hacked === undefined && !document.querySelector('.stage-card img')"), "a tag in a text is words"
        for write in ("page.draw()", "(page.node.servers[1].status = 'x' + Math.random(), page.patch())", "(page.made.notes.notes[page.models.picked] += ' Ещё.', page.models.readTexts())"):
            page.eval(write)
            assert len(self.lines()) == 7 and page.eval("document.activeElement.dataset.t") == "machine-build-text-more", (write, "a drawing leaves it open, and the keyboard on its press")
        # Another model's text is its own; the first one waits as it was left.
        page.eval(f"page.made.notes.params[{json.dumps(MadeUp.TEXTS)}] = page.made.notes.params[{json.dumps(MadeUp.WRITTEN)}]")
        self.show(MadeUp.TEXTS)
        assert len(self.lines()) == 3, "another model's text is folded"
        self.show(MadeUp.WRITTEN)
        assert len(self.lines()) == 7, "opened, it stays open"
        page.eval(f"document.querySelector('{self.MORE}').focus()")
        page.key("Enter", 13)
        assert len(self.lines()) == 3 and page.eval("document.activeElement.innerText") == "Показать ещё 4 строки", ("Enter folds it, and the keyboard is on the press", page.eval("document.activeElement.innerText"))
        for lines, press in ((4, None), (5, "Показать ещё 2 строки"), (8, "Показать ещё 5 строк"), (24, "Показать ещё 21 строку")):
            page.eval(f"page.made.notes.params[page.models.picked] = Array({lines}).fill('Строка: слово').join('\\n\\n'); page.models.readTexts()")
            assert (len(self.lines()), page.eval(f"document.querySelector('{self.MORE}')?.innerText ?? null")) == (4 if press is None else 3, press), (lines, self.says())
        page.eval(f"page.made.notes.params[page.models.picked] = {json.dumps(MadeUp.LINES[2])}; page.models.readTexts()")
        line, = self.lines()
        assert line["command"]["rows"] > 1 and not line["command"]["cut"], ("a short text shows its command whole", line)

    def sight(self):
        """Folded far down a long text, the press is under the hand's eye; opened, the text stays where it was read."""
        page = self.page.open(1440, 560)
        page.eval(f"page.made.notes.params[{json.dumps(MadeUp.WRITTEN)}] = Array(40).fill('Строка: слово за словом').join('\\n'); page.made.notes.comments[{json.dumps(MadeUp.WRITTEN)}] = 'слово '.repeat(400)")
        self.show(MadeUp.WRITTEN)
        page.eval(f"document.querySelector('{self.MORE}').scrollIntoView({{ block: 'end' }})")
        stage = "document.querySelector('[data-build-stage]')"
        was = page.eval(f"{stage}.scrollTop")
        page.click(self.MORE)
        assert len(self.lines()) == 40 and page.eval(f"{stage}.scrollTop") == was, ("opened, the block stands where it stood", was, page.eval(f"{stage}.scrollTop"))
        page.eval(f"document.querySelector('{self.MORE}').scrollIntoView({{ block: 'end' }})")
        page.eval("page.node.servers[1].status = 'z'; page.draw()")
        assert page.eval(f"{stage}.scrollTop") > 500, "a drawing leaves it where it was scrolled to"
        page.click(self.MORE)
        room, press = page.eval(f"(() => {{ const r = {stage}.getBoundingClientRect(), p = document.querySelector('{self.MORE}').getBoundingClientRect(); return [[r.top, r.bottom], [p.top, p.bottom]]; }})()")
        assert len(self.lines()) == 3 and room[0] <= press[0] and press[1] <= room[1] + 1 and page.eval("scrollY") == 0, ("the press that folded it is in sight", room, press)

    def links(self):
        """An address in any of the three texts is a link of its own tab; the sign after it is not of it; the rest of a description is words."""
        page = self.page.open()
        self.show(MadeUp.WRITTEN)
        got = page.eval("""[...document.querySelectorAll(".stage-card a")].map((a) => ({ part: a.closest("section").dataset.tId, says: a.innerText, href: a.getAttribute("href"), hover: a.title, target: a.target, rel: a.rel, line: getComputedStyle(a).textDecorationLine }))""")
        want = [("note", "acme.test/tern_(bird)", "https://acme.test/tern_(bird)"), ("note", "localhost:7860/", "http://localhost:7860/"),
                ("params", "acme.test/docs/tern-voice", "https://www.acme.test/docs/tern-voice"), ("comment", "acme.test/x?a=1&b=2", "https://acme.test/x?a=1&b=2")]
        assert [(one["part"], one["says"], one["href"]) for one in got] == want, got
        assert all(one["hover"] == one["href"] and one["target"] == "_blank" and one["rel"] == "noopener" and one["line"] == "underline" for one in got), got
        assert self.says("note") == "Tern Voice слышит речь: temperature 0.7 (acme.test/tern_(bird)). Второй адрес localhost:7860/.", ("a description is its words alone", self.says("note"))
        assert self.says("comment") == "Запуск: llama-server -m a.gguf --port 1, разбор acme.test/x?a=1&b=2" and not page.eval(f"!!document.querySelector('{self.PART.format('comment')} code')"), ("and so is a comment", self.says("comment"))
        page.eval("document.querySelector('.stage-card a').focus()")
        assert page.eval("(() => { const a = document.querySelector('.stage-card a'); return document.activeElement === a; })()"), "the keyboard comes to an address"
        page.eval("page.draw()")
        assert page.eval("document.activeElement.innerText") == "acme.test/tern_(bird)", "and stays on it over a drawing"

    def kept(self):
        """Only the showing changed: the field has the text as it is kept, letter for letter, and so has what is sent."""
        page = self.page.open()
        self.show(MadeUp.WRITTEN)
        for part, text in (("note", "notes"), ("params", "params"), ("comment", "comments")):
            page.click(f'[data-t="machine-build-text-edit"][data-t-id="{part}"]')
            kept = page.eval(f"page.made.notes.{text}[page.models.picked]")
            assert page.eval("document.activeElement.value") == kept, (part, "the field has the words as they are kept")
            page.click(f'[data-t="machine-build-text-save"][data-t-id="{part}"]')
            assert page.eval("page.sent.at(-1).note") == kept, (part, "and sends them so", page.eval("page.sent.at(-1)"))

    def tongues(self):
        """The press and the command in every language, on a narrow screen of a computer: nothing runs out sideways."""
        said = {"en": ("Show 4 more lines", "Collapse", "Copy command"), "de": ("4 weitere Zeilen anzeigen", "Einklappen", "Befehl kopieren"), "es": ("Mostrar 4 líneas más", "Contraer", "Copiar comando"),
                "zh": ("再显示 4 行", "收起", "复制命令"), "ar": ("عرض 4 أسطر أخرى", "طي", "نسخ الأمر")}
        for lang, (more, less, copy) in said.items():
            page = self.page.open(1024, 768, lang=lang)
            self.show(MadeUp.WRITTEN)
            assert page.eval(f"document.querySelector('{self.MORE}').innerText") == more and page.eval(f"document.querySelector('{self.COPY}').title") == f"Запуск: {copy}", (lang, self.says())
            page.click(self.MORE)
            assert page.eval(f"document.querySelector('{self.MORE}').innerText") == less and self.lines()[2]["command"]["text"] == MadeUp.COMMAND, (lang, self.says())
            stage = page.eval("page.block()")["stage"]
            assert stage["spread"] <= stage["wide"], (lang, "nothing runs out sideways", stage)

    def phone(self):
        """A phone: the plate is as wide as the card's words, its press is under a finger, a cut command is copied whole."""
        page = self.page.open(393, 852, touch=True)
        self.show(MadeUp.WRITTEN)
        for whole in (False, True):
            if whole:
                page.eval(f"document.querySelector('{self.MORE}').scrollIntoView({{ block: 'center' }})")
                page.tap(self.MORE)
                time.sleep(.1)
            got, block = self.lines(), page.eval("page.block()")
            assert len(got) == (7 if whole else 3) and block["stage"]["spread"] <= block["stage"]["wide"] and page.eval("document.documentElement.scrollWidth <= innerWidth"), (whole, "nothing scrolls sideways", block["stage"])
            assert all(block["card"]["left"] < one["at"]["left"] and one["at"]["right"] < block["card"]["right"] for one in got), (whole, "the lines stand inside the card", got, block["card"])
            page.eval(f"document.querySelector('{self.COPY}').scrollIntoView({{ block: 'center' }}); page.copied.length = 0")
            page.tap(self.COPY)
            time.sleep(.1)
            assert page.eval("page.copied") == [MadeUp.COMMAND], (whole, "a tap copies the command whole", page.eval("page.copied"))


class Runner:
    NAME = "model card"
    CASES = {"name": (NameCases, ("desk", "moves", "fits", "still", "survives", "another", "pressed", "tongues", "phone")),
             "card": (CardCases, ("facts", "links", "one_card", "rooms", "rating", "writes", "unread", "keys", "tongues", "phone")),
             "text": (TextCases, ("marks", "taken", "command", "fold", "sight", "links", "kept", "tongues", "phone"))}

    @staticmethod
    def page():
        """What the page is made of: its made-up models and its script."""
        return MadeUp().html() + PAGE

    def run(self, only="", shots=None):
        binary = Chrome.find()
        if not binary:
            print("SKIPPED: Chrome not found")
            return 0
        links = "".join(line.replace('href="/css/', 'href="/static/css/') for line in (ROOT / "static/index.html").read_text(encoding="utf-8").splitlines()
                        if 'href="/css/' in line)
        http.server.ThreadingHTTPServer.request_queue_size = 512
        failed = []
        with tempfile.TemporaryDirectory() as folder, http.server.ThreadingHTTPServer(("127.0.0.1", 0), BoardPage) as server:
            server.daemon_threads = True
            server.harness = Path(folder, "page.html")
            server.harness.write_text('<!doctype html><html><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">'
                                      + links + self.page(), encoding="utf-8")
            threading.Thread(target=server.serve_forever, daemon=True).start()
            chrome = Chrome(binary)
            try:
                for group, (cases, names) in self.CASES.items():
                    for name in names:
                        if only and only not in f"{group} {name}":
                            continue
                        began = time.monotonic()
                        try:
                            getattr(cases(Page(chrome, BoardPage.machine_url(server))), name)()
                            print(f"OK {group} {name} · {time.monotonic() - began:.1f} s", flush=True)
                        except Exception:  # noqa: BLE001 — every case is told of
                            failed.append(f"{group} {name}")
                            print(f"FAILED {group} {name}\n{traceback.format_exc()[-1800:]}", flush=True)
            finally:
                chrome.close()
                server.shutdown()
        print(f"{self.NAME} FAILED: " + ", ".join(failed) if failed else f"{self.NAME} OK")
        return 1 if failed else 0


if __name__ == "__main__":
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", default="")
    asked.add_argument("--shots", type=Path)
    said = asked.parse_args()
    sys.exit(Runner().run(said.only, said.shots))
