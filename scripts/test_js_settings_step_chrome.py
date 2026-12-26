#!/usr/bin/env python3
"""The «Settings» step of a machine's page in a real Chrome (issue #752, the owner's choice of 2026-12-22, «5 · Пульт в строках»): what only a browser knows.

What a row, a field, a tile and the command say is pinned in node: test_js_settings_step.py, test_js_cell_settings.py, test_js_launch_settings_step.py. Here is
what an eye and a hand meet: how many rows stand in the block of a window and how far the table is scrolled; that no part of a row lies over another at any
width; that nothing moves when a set is picked, and nothing is taken from under a hand by an answer of the controller or a reading of the board; the slider
under a pen, the mouse and a finger, and that a finger which scrolls the table from it changes no number; where Tab goes, and that a control with the
keyboard is never under a head or the command; the menu of a tile, its long name, its way to the path; that the step is the same whichever way it is opened.
Where the bar of what is not applied stands is test_js_settings_bar_chrome.py's.
The page is drawn over the real modules and stylesheets of this tree, with made-up models, sets and answers; the mouse, the keys and a finger are Chrome's own.

Needs Google Chrome (or Chromium): without one it prints «SKIPPED: Chrome not found» and ends with 0. CI's images have none, so it is not named
in .github/workflows/ci.yml (scripts/check_ci_coverage.py EXEMPT); AGENTS.md says when to run it. `--only table`, `--only hands` and `--only fresh` are its
three parts: they may run at once.

Run: python3 scripts/test_js_settings_step_chrome.py [--only words-of-a-case] [--shots DIR]
"""
import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_js_build_focus import ROOT  # noqa: E402
from test_js_engine_step_chrome import Cases as StepCases, MadeUp as Engines  # noqa: E402
from test_js_model_card_chrome import PAGE, Runner  # noqa: E402

#: What this step's page has over the machine's (test_js_model_card_chrome.py PAGE): the aliases, the form of a saved build, the controller that builds a
#: command and weighs the memory, and how the step is read.
SETTINGS = r"""
<script type="module">
while (!window.page?.words && !window.problem) await new Promise((done) => setTimeout(done, 5));
try {
const R = "/static/js/";
const { AliasCatalogReader } = await import(R + "build-values.js");
const { AliasFavorites } = await import(R + "alias-favorites.js");
const { CELL_DETAILS } = await import(R + "cell-details-control.js");
const { CELL_SETTINGS: settings } = await import(R + "cell-settings.js");
const { LaunchConfig } = await import(R + "launch-config.js");
const { LaunchLine } = await import(R + "launch-line.js");
const { MachineModels } = await import(R + "machine-models.js");
const { ModelFitsReading } = await import(R + "model-fits.js");
const { RamPlanAsk } = await import(R + "ram-plan.js");
const { SettingsPaint } = await import(R + "settings-paint.js");
const { setTopology, state } = await import(R + "state.js");
const { UI_MENUS } = await import(R + "ui-menus.js");
const { SavedForm } = await import("/scripts/_js_saved_form.mjs");
const { made, build, models, draw, patch, node, topology } = page;
AliasCatalogReader.PAGE.data = { ok: true, groups: made.groups, aliases: made.aliases, roles: made.roles, unread: 0, engineIds: made.ids };
Object.assign(ModelFitsReading.PAGE, { fits: {}, state: "read" });
// The controller. It builds the command of the values it is given, each word with the alias it is of; `late` holds its answers back until they are let go.
const asked = [], late = { on: false, waits: [] };
const line = async (config, values, engineId) => {
  asked.push({ values: { ...values }, engineId });
  if (late.on) await new Promise((done) => late.waits.push(done));
  const words = [["/srv/engines/llama-server", "service", null], ["--model", "service", null], [`/srv/models/${config.MODEL_FILE}`, "service", null], ["--port", "service", null], ["22601", "service", null]];
  for (const { id, commands, role } of made.aliases) {
    // The controller names the model's own window where nobody set one.
    const of = commands[engineId], value = values?.[id] ?? (role === "context" && engineId === "E3" ? 262144 : undefined);
    for (const word of !of || value === undefined ? [] : typeof value === "boolean" ? of[value ? "on" : "off"] || [] : of.words) words.push([word.replace("{v}", value), "alias", id]);
  }
  return { ok: true, basis: "values", tokens: words.map(([word]) => word), sources: words.map(([, of]) => of), aliases: words.map(([, , id]) => id), command: words.map(([word]) => word).join(" ") };
};
// The stars of /params are kept by the controller, one list for every person.
const stars = new AliasFavorites(async (path, { id, starred }) => ({ paramFavorites: [...stars.ids.filter((one) => one !== id), ...(starred ? [id] : [])] }));
stars.ids = [];
// ── a saved build: its record is the machine's own, and the form writes it there as a save does ──
const server = (key) => node.servers.find((one) => one.cellId === key);
const form = new SavedForm({ read: (key) => { const { slotConfig, slotValues, engineId } = server(key); return { config: slotConfig, values: slotValues, engineId }; },
  write: (key, { config, values, engineId }) => { Object.assign(server(key), { slotConfig: config, slotValues: values, engineId }); setTopology({ ...topology }); draw(); } });
settings.lines.ask = (config, hostId, engineId, values) => line(config, values, engineId);
settings.basisAsk = async () => "values";
settings.bind(document, { form, confirm: async () => true, admin: () => true, catalog: { data: { sets: made.sets, engineCatalog: made.catalog }, read: async () => ({}), favorites: stars } });
UI_MENUS.bind();
CELL_DETAILS.bind(document);
// ── a new build: its sets, and what its start keeps of it ──
const memory = { ram: { reserveMiB: 40960, who: "llama.cpp" }, ceiling: { highMiB: 47104, totalMiB: 131072, needMiB: 45056, measured: true, raised: true } };
Object.assign(build, { everRead: true, sets: made.sets, makerNow: made.maker, makerEngineId: "E3", engineCatalog: made.catalog, defaults: () => made.defaults, trained: (path) => state.models.find((row) => row.path === path)?.ggufMeta?.contextLength,
  caravan: (launch) => LaunchConfig.caravan(launch), favorites: () => stars, aliases: async () => null, ask: async () => ({ sets: made.sets, warnings: {}, makerNow: made.maker, makerEngineId: "E3", engineCatalog: made.catalog }) });
Object.assign(build.panel.deps, { config: async (launch) => LaunchConfig.of(launch), preview: (config, values, engineId) => line(config, values, engineId), write: async () => ({}), admin: () => true });
build.panel._line = new LaunchLine(() => build.panel.deps, { ram: new RamPlanAsk({ delay: 0, call: async () => { if (page.weighs) await page.weighs; return memory; } }) });

const at = (el) => { const r = el.getBoundingClientRect(); return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, wide: r.width, high: r.height }; };
const words = (el) => el.innerText.replace(/\s+/g, " ").trim();
const all = (what, from = document) => [...from.querySelectorAll(what)];
const seen = (el) => el.getClientRects().length > 0 && getComputedStyle(el).visibility !== "hidden";
const cut = (el) => el.scrollWidth > el.clientWidth + 1;
const room = () => document.querySelector("[data-setting-room]");
const list = () => SettingsPaint.scroller(room());
const row = (id) => room().querySelector(`[data-setting-row="${id}"]`);
const stage = document.head.appendChild(document.createElement("style"));
// The letters of an element and not its box: what an eye sees of a name shorter than its column.
const letters = (el) => { const range = document.createRange(); range.selectNodeContents(el); const r = range.getBoundingClientRect(), box = el.getBoundingClientRect(); return { left: Math.max(r.left, box.left), right: Math.min(r.right, box.right), top: r.top, bottom: r.bottom }; };
/** Whether a press lands on `el` wherever it is seen: at its middle line, near its ends. */
const pressable = (el) => { const r = el.getBoundingClientRect(); return r.width > 0 && [.12, .5, .88].every((x) => { const top = document.elementFromPoint(r.left + r.width * x, r.top + r.height / 2); return !!top && (top === el || el.contains(top)); }); };
/** What has the keyboard, and how much of it is seen: `whole` when no head, no command and no edge lies over it. */
const held = () => {
  const el = document.activeElement;
  if (!el || el === document.body) return { is: "" };
  // A box has its own «×» or arrow over its end: they are its parts.
  const r = el.getBoundingClientRect(), range = el.type === "range", own = el.closest(".sr-field, .setting-find") || el;
  const whole = [.15, .5, .85].every((y) => [range ? .5 : .1, .5, range ? .5 : .9].every((x) => { const top = document.elementFromPoint(r.left + r.width * x, r.top + r.height * y); return !!top && own.contains(top); }));
  return { is: el.dataset.t || el.id || Object.keys(el.dataset)[0] || el.tagName, row: el.closest("[data-setting-row]")?.dataset.settingRow || "", whole, at: at(el), step: !!el.closest("[data-setting-room], [data-setting-foot]") };
};
Object.assign(page, {
  settings, details: CELL_DETAILS, form, asked, late, stars, memory, held, server,
  /** The stage given the size a block of a window has; nothing gives it back what the window gives. */
  block(wide, high) { stage.textContent = wide ? `.machine-build [data-build-stage] { width: ${wide}px !important; min-width: 0 !important; max-width: none !important; height: ${high}px !important; min-height: 0 !important; max-height: none !important; flex: none !important; }` : ""; },
  /** The answers of the controller have come, and are on the page. */
  async quiet() { for (let n = 0; n < 400; n++) { await new Promise((done) => setTimeout(done, 10)); if (room() && !room().querySelector(".is-asking") && !document.querySelector('[data-t-id="ceiling"][data-t-state="asking"]')) return true; } throw new Error("the command did not come"); },
  /** Waits for what the browser does in a time of its own — a block measured anew, a save that landed —, no longer than 4 s: the computer may be busy. */
  async comes(what) { for (let n = 0; n < 400 && !what(); n++) await new Promise((done) => setTimeout(done, 10)); return !!what(); },
  /** A saved build shown on its settings, and its command. */
  async saved(id) { page.inspect(id, "params"); await page.quiet(); },
  /** A new build of a model with an engine ID and a file, and the set of this key taken, or none. */
  async fresh(set = "", { model = made.CODER, engine = "E3", quant = "Q5_K_M", wait = true } = {}) {
    page.inspect(""); models.pick(""); draw(); models.pick(model); await models.readTexts(); draw();
    build.empty("params"); build.pick("engine", engine); build.pick("quant", state.models.find((one) => one.path.startsWith(`${model}/`) && one.path.includes(quant)).path);
    if (set) build.pick("params", set);
    build.step = "params"; draw();
    if (wait) await page.quiet();
  },
  /** What the machine reports of a build: the block is written over itself, as the board does it. */
  report(id, over) { Object.assign(server(id), over); setTopology({ ...topology }); patch(); },
  row: (id) => { const el = row(id); return el && { at: at(el), says: words(el), name: words(el.querySelector(".sr-name")), changed: el.classList.contains("is-changed"), value: (el.querySelector(".sf-box input") || el.querySelector(".vc-input"))?.value ?? "",
    pressed: all('.ui-seg-opt[aria-pressed="true"]', el).filter(seen).map(words).join(), note: words(el.querySelector(".sr-note") || el), line: words(el.querySelector(".sr-line") || el.querySelector(".sr-name")), place: el.closest("[data-setting-place]").dataset.settingPlace }; },
  /** The step as an eye reads it: the rows with their parts, what scrolls them, what stands over and under them. */
  look() {
    const here = room(), box = list(), command = here.querySelector(".setting-command"), code = command?.querySelector(".setting-command-words"), foot = document.querySelector("[data-setting-foot]");
    const parts = (el) => all(".sr-star, .sr-name, .sr-field > *, .sn-was, .sn-advice, .sr-note:not(:has(.sn-was, .sn-advice)), .sr-line", el).filter((one) => seen(one) && one.getBoundingClientRect().width > 1)
      .map((one) => ({ is: one.className.baseVal ?? one.className.split(" ")[0], ...(one.matches(".sr-name, .sr-note, .sn-was, .sn-advice, .sr-line") ? letters(one) : at(one)), whole: !cut(one) }));
    return { stage: at(here.closest("[data-build-stage]")), room: at(here), list: { ...at(box), high: box.clientHeight, holds: box.scrollHeight, wide: box.clientWidth, spread: box.scrollWidth, from: box.scrollTop },
      facts: all(".stage-facts > dl > div", here).filter(seen).map((one) => ({ id: one.dataset.tId, says: words(one), label: !cut(one.querySelector("dt")), whole: !cut(one.querySelector("dd")), at: at(one) })),
      tools: all(".setting-find, .setting-tabs > button, .setting-act", here).filter(seen).map((one) => ({ is: one.className || one.dataset.settingTab, says: words(one), tip: one.title, whole: !cut(one), at: at(one) })),
      rows: all("[data-setting-row]", here).filter(seen).map((one) => ({ id: one.dataset.settingRow, main: one.classList.contains("is-main"), at: at(one), parts: parts(one) })),
      tiles: all(".set-tile", here).filter(seen).map((one) => ({ id: one.querySelector("[data-t-id]").dataset.tId, on: one.classList.contains("is-on"), says: all(".set-tile-press > *", one).map((part) => part.textContent.replace(/\s+/g, " ").trim()), at: at(one), whole: all("small", one).every((part) => !cut(part)) })),
      command: command && { at: at(command), says: code ? code.innerText : "", at_code: code && at(code), lit: all(".is-lit", command).map((one) => ({ says: words(one), at: at(one) })) },
      foot: foot?.firstElementChild ? { at: at(foot), says: words(foot) } : null };
  },
  /** Which head of a group stands at the top of what scrolls, and whose rows stand under it. */
  head() {
    const box = at(list()), top = document.elementFromPoint(box.left + 40, box.top + 12)?.closest(".setting-group-head"), under = document.elementFromPoint(box.left + 60, box.top + 40)?.closest("[data-setting-place]");
    return [top?.closest("[data-setting-place]")?.dataset.settingPlace || "", under?.dataset.settingPlace || ""];
  },
  /** How the step stands: what a person would call another view of it. */
  view() { const got = page.look(); return { tab: room().querySelector('[data-setting-tab][aria-pressed="true"]')?.dataset.settingTab, rows: got.rows.map((one) => one.id), fields: all("input:not([type=search])", room()).filter(seen).length, stars: all(".cws-star", room()).filter(seen).length,
    facts: got.facts.map((one) => one.says), command: got.command.says, says: all(".setting-say", room()).map(words) }; },
  pressable: (what) => { const el = document.querySelector(what); return !!el && pressable(el); },
  /** How much of a picture is not its ground, the colour most of it is of: words painted, and not only given their place. */
  async ink(png) {
    const image = await createImageBitmap(new Blob([Uint8Array.from(atob(png), (one) => one.charCodeAt(0))])), paper = new OffscreenCanvas(image.width, image.height).getContext("2d"), seen = new Map();
    paper.drawImage(image, 0, 0);
    const dots = new Uint32Array(paper.getImageData(0, 0, image.width, image.height).data.buffer);
    for (const dot of dots) seen.set(dot, (seen.get(dot) || 0) + 1);
    return 1 - Math.max(...seen.values()) / dots.length;
  },
  /** Where the hand of a slider is and the ends its middle goes between; `same`: it is the very element `mark` looked at, not another in its place. */
  hand(what) { const el = document.querySelector(what), r = el.getBoundingClientRect(), from = r.left + 6, to = r.right - 6; return { x: from + (to - from) * (el.value - el.min) / (el.max - el.min || 1), y: r.top + r.height / 2, from, to, says: el.getAttribute("aria-valuetext"), held: document.activeElement === el, same: el === page.marked }; },
  mark(what) { page.marked = document.querySelector(what); },
  /** What the browser tells of a finger on a slider from now on: its events, in their order; for how many ms the page had stood when the finger came; whether something else was pressed. */
  watch() { page.told = []; page.stood = null; page.pressed = false; if (page.watched) return; page.watched = true; let last = -Infinity, at = 0;
    document.addEventListener("scroll", ({ target, timeStamp }) => { if (target === list()) { page.pace = Math.abs(target.scrollTop - at) / (timeStamp - last) * 1000; at = target.scrollTop; } last = timeStamp; }, true);
    document.addEventListener("click", (event) => { page.pressed ||= !event.target.matches?.("[data-setting-slide]"); }, true);
    for (const type of ["pointerdown", "input", "pointercancel", "pointerup"]) document.addEventListener(type, (event) => { if (!event.target.matches?.("[data-setting-slide]")) return; page.told.push(type); if (type === "pointerdown") page.stood = event.timeStamp - last; }, true); },
  /** `what` in the middle of what scrolls, once that stands for `rest` ms: thrown by a finger it flies on, and carries off what is put in the middle meanwhile. */
  async bring(what, rest) {
    const wait = (ms) => new Promise((done) => setTimeout(done, ms));
    for (let n = 0; n < 40; n++) {
      document.querySelector(what).scrollIntoView({ block: "center" });
      const put = list().scrollTop, till = performance.now() + rest;
      while (list().scrollTop === put && performance.now() < till) await wait(10);
      if (list().scrollTop === put) return true;
      await wait(50);
    }
    throw new Error("the table flies on and on");
  },
  /** The table scrolled past its first slider, by so many px. */
  past(by) { const box = list(); box.scrollTop += document.querySelector("[data-setting-slide]").getBoundingClientRect().top - box.getBoundingClientRect().top + by; },
  /** The slider that goes by in the middle of what scrolls, now, not too fast for a finger to come upon it: a place on it, away from its hand. */
  passing() { if (page.pace > 250) return null; const { top, bottom } = list().getBoundingClientRect(); for (const el of document.querySelectorAll("[data-setting-slide]")) { const r = el.getBoundingClientRect(); if (r.top > top + 40 && r.bottom < bottom - 40) return { x: r.left + r.width * (el.value - el.min < (el.max - el.min) / 2 ? .7 : .3), y: r.top + r.height / 2 }; } return null; },
  /** The answers held back, let go; from now on they come at once. */
  let() { late.on = false; for (const go of late.waits.splice(0)) go(); },
  /** How the words of a long name move under the mouse: `most`, how far they go to the left, and whether their end comes to the edge of their room. */
  rides(what) {
    const box = document.querySelector(what), [motion] = box.getAnimations({ subtree: true }).filter((one) => one instanceof CSSAnimation);
    if (!motion) return null;
    const { duration } = motion.effect.getTiming(), ends = [];
    motion.pause();
    for (let n = 0; n <= 40; n++) { motion.currentTime = duration * n / 20; const range = document.createRange(); range.selectNodeContents(box); ends.push(range.getBoundingClientRect().right - box.getBoundingClientRect().right); }
    motion.play();
    return { from: Math.max(...ends), to: Math.min(...ends) };
  },
  /** The list of a menu that stands open: where it is, and which of its items a press lands on. */
  menu() { const open = all(".ui-menu-list").find((one) => seen(one)); return open && { at: at(open), items: all(".ui-menu-item", open).map((one) => ({ says: words(one), top: pressable(one) })) }; },
});
draw();
page.stepReady = true;
} catch (error) { window.problem = error.stack; }
</script>
"""


class MadeUp(Engines):
    """Models, builds and sets nobody has, over the aliases of the contract (contract/build_values.json). An alias is known by no word: its ID is a number, as
    /params gives it, so that nothing of the page can know a setting by it."""

    CODER, OTHER = "Tern-Coder-30B-A3B-GGUF", "Tern-Next-35B-GGUF"
    #: The contract's engine IDs → the machine's.
    ON = {"E1": "E3", "E2": "E1"}
    KV = ("f32", "f16", "q8_0", "q4_1", "q4_0", "iq4_nl")
    LONG = "Our whole evening of trials, the third one, with a long window and few requests"

    def __init__(self):
        super().__init__()
        said = json.loads((ROOT / "contract" / "build_values.json").read_text(encoding="utf-8"))
        self.id_of = {alias["id"]: f"u-{n:03}" for n, alias in enumerate(said["aliases"], 1)}
        self.aliases = [{**alias, "id": self.id_of[alias["id"]], "commands": {self.ON[number]: dict(of) for number, of in alias["commands"].items() if number in self.ON}} for alias in said["aliases"]]
        alias = {one["id"]: one for one in self.aliases}
        alias[self.id_of["kv-cache"]]["commands"]["E3"]["choices"] = list(self.KV)
        alias[self.id_of["slot-similarity"]]["name"] = "How alike a prompt must be to share one slot"
        alias[self.id_of["cache-ram"]]["comment"] = "The memory of the conversations. " + "It keeps what was said, so that a second question does not read the first one again. " * 7
        self.groups = said["groups"]
        self.roles = [{"id": one["role"], "holder": one["id"]} for one in self.aliases if one["role"]]
        self.defaults = {"CTX_SIZE": "", "CACHE_TYPE_K": "q8_0", "CACHE_TYPE_V": "q8_0", "ENABLE_FLASH_ATTN": "1", "ENABLE_JINJA": "1", "PARALLEL": "1"}
        advice = [["--temp", "1.0"], ["--top-p", "0.95"], ["--top-k", "20"], ["--min-p", "0.01"], ["--cache-ram", "2048"], ["--repeat-penalty", "1.05"]]
        self.rows = [{"kind": "model", "path": f"{name}/acme/{quant}/{name}-{quant}.gguf", "sizeGb": gb, "advice": advice, "ggufMeta": {"contextLength": 262144}}
                     for name, quant, gb in ((self.CODER, "Q4_K_M", 17.3), (self.CODER, "Q5_K_M", 20.2), (self.OTHER, "Q4_K_M", 20.0))]
        # What a build keeps: numbers, a list, switches that are on, eleven that are off. Its window is the model's own.
        off = ("context-shift", "swa-full", "cache-idle-slots", "continuous-batching", "embedding-mode", "op-offload", "repack", "warmup", "check-tensors", "built-in-tools", "skip-chat-parsing")
        self.full = self.values(parallel="1", temperature="0.7", batch="1024", ubatch="1024", pooling="mean", **{"kv-cache": "q8_0", "top-p": "0.8", "top-k": "20", "cache-ram": "8192", "context-checkpoints": "32",
                                "slot-similarity": "0.5", "primary-gpu": "0", "reasoning-format": "none"}, **dict.fromkeys(("jinja", "flash-attention", "unified-cache", "kv-offload"), True), **dict.fromkeys(off, False))
        path = self.rows[1]["path"]
        self.servers = [{**self.server("c1", "llama-server", "E3", path), "clientId": "box", "slotValues": self.full},
                        {**self.server("c2", "llama-server", "E3", self.rows[0]["path"]), "clientId": "box", "slotValues": self.values(context="32768", parallel="4", temperature="0.2")},
                        {**self.server("c3", "vllm", "E1", self.rows[2]["path"]), "clientId": "box", "slotValues": {}}]
        self.maker = {self.CODER: self.values(temperature=0.6, **{"top-p": 0.95, "top-k": 30})}
        self.sets = [{"id": "s-1", "name": "262144", "source": "owner", "values": {**self.full, **self.values(context=262144)}, "changed": "2026-12-01"},
                     {"id": "s-2", "name": self.LONG, "source": "owner", "values": self.values(context=65536, parallel=2, temperature=0.3), "changed": "2026-12-02"}]
        self.notes["params"] = {self.CODER: "Sampling: temperature 1.0, top_p 0.95."}
        self.fits = {}

    def values(self, **said):
        return {self.id_of[name]: value for name, value in said.items()}

    def html(self):
        said = json.dumps({**vars(self), "CODER": self.CODER}, ensure_ascii=False).replace("</", "<\\/")
        return f'<script type="application/json" id="made-up">{said}</script>'


class Cases(StepCases):
    """The page, and what every case of the step does with it."""

    READY = "stepReady"
    MADE = MadeUp()
    #: The blocks of three windows of a computer: 1840 × 900, 1432 × 900 and 1024 × 768 px.
    WIDE, DESK, SMALL = (1568, 490), (1187, 490), (931, 490)
    ALL = '[data-setting-tab="all"]'

    @classmethod
    def id(cls, name):
        return cls.MADE.id_of[name]

    def look(self):
        return self.page.eval("page.look()")

    def row(self, name):
        return self.page.eval(f"page.row({json.dumps(self.id(name))})")

    def at(self, name, part=""):
        return f'[data-setting-row="{self.id(name)}"] {part}'.strip()

    def quiet(self):
        self.page.eval("page.quiet()")

    def comes(self, what):
        """`what`, in the page's own words, has come. What never comes, the case says by what it asserts next."""
        self.page.eval(f"page.comes(() => {what})")

    def saved(self):
        self.comes("document.querySelector('[data-setting-foot]').innerText.startsWith('Сохранено')")

    def ink(self, spot):
        """How much of `spot`, a box in the window, is painted over its ground, by a picture of it."""
        away = self.page.eval("[scrollX, scrollY]")
        clip = {"x": spot["left"] + away[0], "y": spot["top"] + away[1], "width": spot["right"] - spot["left"], "height": spot["bottom"] - spot["top"], "scale": 1}
        return self.page.eval(f"page.ink('{self.page.chrome.call('Page.captureScreenshot', {'format': 'png', 'clip': clip})['data']}')")

    def type(self, selector, word):
        """The value of a field typed anew: a press on it, all of it chosen, the keys."""
        self.page.click(selector)
        self.page.eval(f"document.querySelector({json.dumps(selector)}).select()")
        self.keys_of(word)

    def keys_of(self, word):
        """The keys of a word, one after another. A key's number is that of its capital; a dot has one of its own (46 is «Delete»)."""
        for sign in word:
            self.page.chrome.key(sign, {".": 190}.get(sign, ord(sign.upper())))

    #: The windows a finger works in: a phone's and a tablet's.
    TOUCHED = ((393, 852), (1024, 768))

    def slide(self, name, rest=120):
        """The slider of a setting in the middle of what scrolls, with room to scroll either way, the table still for `rest` ms: where it stands and how far that is scrolled."""
        what = json.dumps(self.at(name, ".sf-slide"))
        self.page.eval(f"page.bring({what}, {rest})")
        return self.page.eval(f"({{ ...page.hand({what}), read: page.look().list.from }})")

    def scrolls(self, name, by):
        """A finger put on the slider of a setting, away from its hand, and drawn across it: the browser scrolls the table by it. How far."""
        for _ in range(5):
            at = self.slide(name)
            x = at["from"] + (at["to"] - at["from"]) * (.7 if at["x"] < (at["from"] + at["to"]) / 2 else .3)
            self.page.eval("page.watch()")
            self.page.chrome.call("Input.synthesizeScrollGesture", {"x": x, "y": at["y"], "xDistance": 0, "yDistance": by, "gestureSourceType": "touch", "speed": 900})
            self.quiet()
            heard = self.page.eval("page.told")
            if heard:       # else the table was still flying on after the gesture before, and the finger came beside the slider
                break
        assert heard[:2] == ["pointerdown", "input"] and heard[-1] == "pointercancel", (name, by, "the finger was on the slider, and the browser took it to scroll", heard)
        return self.look()["list"]["from"] - at["read"]

    def stops(self, state, *steps):
        """The table thrown by a finger flies on by itself; another finger is put on it to stop it, and comes upon a slider. Nothing is changed by it.
        `steps`: how a person comes to the state."""
        page, touch = self.page, lambda kind, *points: self.page.chrome.call("Input.dispatchTouchEvent", {"type": kind, "touchPoints": list(points)})
        for _ in range(12):
            for step in (*steps, lambda: page.tap('[data-setting-tab="all"]'), lambda: page.eval("page.past(700)")):
                step()
                self.quiet()
            before, room, till, at = page.eval(self.STANDS), self.look()["list"], time.time() + 3, None
            page.eval("page.watch()")
            page.chrome.call("Input.synthesizeScrollGesture", {"x": room["left"] + room["wide"] * .3, "y": room["top"] + room["high"] * .25, "xDistance": 0, "yDistance": 260, "gestureSourceType": "touch", "speed": 2500, "preventFling": False})
            while not at and time.time() < till:
                at = page.eval("page.passing()")
            if not at:
                continue
            touch("touchStart", at)
            time.sleep(.06)
            touch("touchEnd")
            self.quiet()
            told, stood, pressed = page.eval("[page.told, page.stood, page.pressed]")
            # Not every finger is in time and comes upon a slider. And a Chrome of a computer presses what lies under a finger that has stopped the table, where a phone's does not.
            if told[:2] == ["pointerdown", "input"] and stood < 150 and not pressed:
                after = page.eval(self.STANDS)
                assert after == before, (state, "the table was stopped", {key: (before[key], after[key]) for key in before if before[key] != after[key]})
                return
        raise AssertionError((state, "no finger came in time to stop the table"))

    def taps(self, name, part):
        """A finger put on the slider of a setting, `part` of its length from its beginning, and lifted. The table has stood for a while: a finger that comes sooner stops it."""
        at = self.slide(name, 250)
        for kind, points in (("touchStart", [{"x": at["from"] + (at["to"] - at["from"]) * part, "y": at["y"]}]), ("touchEnd", [])):
            self.page.chrome.call("Input.dispatchTouchEvent", {"type": kind, "touchPoints": points})
        self.quiet()

    def draws(self, name, to):
        """A finger put on the hand of the slider of a setting and drawn along it to its beginning or its end, a little aslant, as a hand goes."""
        at = self.slide(name)
        for part in range(7):
            point = {"x": at["x"] + (at[to] - at["x"]) * part / 6, "y": at["y"] + 2 * part}
            self.page.chrome.call("Input.dispatchTouchEvent", {"type": "touchMove" if part else "touchStart", "touchPoints": [point]})
            time.sleep(.02)
        self.page.chrome.call("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
        self.quiet()

    #: What a person would call changed by a finger that scrolled the table: the step as it stands, what is kept of a build, the keyboard, what was asked.
    STANDS = """(() => { const { build, form, settings } = page, look = page.look(), hands = [...document.querySelectorAll("[data-setting-slide]")];
      return { ...page.view(), rows: look.rows.map(({ id }) => { const { at, ...said } = page.row(id); return [id, said]; }), foot: look.foot?.says, tiles: look.tiles.map(({ id, on, says }) => [id, on, says]), hands: hands.map((one) => [one.value, one.getAttribute("aria-valuetext")]),
        saved: form.cellId() ? form.valuesNow() : null, dirty: settings.pending(), taken: build.picked.params, edits: { ...build.edits }, draft: build.preferences.draft(build.model, build.runner), keyboard: page.held().row + " " + page.held().is, asked: page.asked.length }; })()"""

    def unmoved(self, *states):
        """In each of these states a finger scrolls the table up and down from the slider of a number and from that of an empty field, and nothing is changed by it.
        A state is its name and how a person comes to it."""
        for name, *steps in states:
            for step in steps:
                step()
            self.quiet()
            for setting in ("context", "temperature", "min-p"):
                for by in (-150, 150):
                    before, went = self.page.eval(self.STANDS), self.scrolls(setting, by)
                    after = self.page.eval(self.STANDS)
                    # Over the first row there is nothing to scroll to: the browser takes the gesture all the same.
                    assert went > 40 or by > 0, (name, setting, by, "the table was scrolled", went)
                    assert after == before, (name, setting, by, {key: (before[key], after[key]) for key in before if before[key] != after[key]})

    def told(self, *states):
        """In each of these states, one after another, the machine reports, and the block is written over itself or the page is drawn anew: nothing of the step is another
        after it. A state is its name and how a person comes to it."""
        for name, *steps in states:
            for step in steps:
                step()
            self.quiet()
            before = self.page.eval("({ ...page.look(), ...page.view() })")
            for write in ("page.report('c1', { note: 'the machine told of it' })", "page.draw()"):
                self.page.eval(write)
                after = self.page.eval("({ ...page.look(), ...page.view() })")
                assert after == before, (name, write, {key: (before[key], after[key]) for key in before if before[key] != after[key]})

    def both(self):
        """A saved build and a new one, each with all a row can say: a value changed, one refused, advice not taken, a value of a set."""
        page = self.page
        yield "saved", lambda: (page.eval("page.saved('c1')"), self.type(self.at("batch", "input"), "2"), self.type(self.at("top-p", ".sf-box input"), "9"), self.quiet())
        yield "new", lambda: (page.eval("page.fresh('set:s-1')"), self.type(self.at("parallel", ".sf-box input"), "3"), self.type(self.at("top-p", ".sf-box input"), "9"), page.eval("page.settings && 1"))


class TableCases(Cases):
    """The table as an eye meets it."""

    def nine(self):
        """The block of a window of 1432 × 900 px, 1187 × 490: nine rows and more are read without scrolling, in every language. That of a large one, 1568 × 490:
        the whole table is three screens at the most. A row is 32 px high, one of «Главное» 33."""
        page, read = self.open(1980, 1000), {}
        for lang in self.LANGS:
            page.eval(f"page.setLang('{lang}').then(page.draw)")
            for block in (self.DESK, self.WIDE):
                page.eval(f"page.block({block[0]}, {block[1]})")
                page.eval("page.saved('c1')")
                got = self.look()
                box, command = got["list"], got["command"]
                whole = [one for one in got["rows"] if one["at"]["top"] >= box["top"] and one["at"]["bottom"] <= min(box["bottom"], command["at"]["top"]) + .5]
                read[lang, block[0]] = (len(whole), round(box["holds"] / box["high"], 2))
                assert len(whole) >= 9, (lang, block, "nine rows without scrolling", len(whole), box)
                assert box["holds"] <= 3 * box["high"], (lang, block, "three screens at the most", box)
                assert {(one["main"], one["at"]["high"]) for one in got["rows"]} == {(True, 33), (False, 32)}, (lang, block, [(one["id"], one["at"]["high"]) for one in got["rows"]])
                assert box["spread"] <= box["wide"], (lang, block, "nothing is scrolled sideways", box)
        print("  rows in sight, screens of the table:", {f"{lang} {wide}": said for (lang, wide), said in read.items()})

    #: Where the step's own sheet changes the row or the head, both sides of the border, and the blocks of the windows.
    WIDTHS = (1700, 1568, 1441, 1439, 1302, 1299, 1187, 1041, 1039, 931, 861, 859, 761, 759, 721, 719, 666, 561, 559, 480, 440, 421, 419, 393, 361, 332, 329, 320)

    def columns(self):
        """At no width does a part of a row lie over another, the words of the maker's advice are whole, and the search, the tabs and the presses beside it
        neither lie over one another nor leave the step. In every language."""
        page = self.open(1980, 1000)
        for lang in self.LANGS:
            page.eval(f"page.setLang('{lang}').then(page.draw)")
            for kind, make in self.both():
                page.eval("page.block(1568, 490)")
                make()
                for wide in self.WIDTHS:
                    page.eval(f"page.block({wide}, 490)")
                    page.eval("page.draw()")
                    where, got = (lang, kind, wide), self.look()
                    for one in got["rows"]:
                        parts = one["parts"]
                        for n, part in enumerate(parts):
                            assert part["left"] >= got["list"]["left"] - .6 and part["right"] <= got["list"]["right"] + .6, (where, one["id"], "inside the table", part)
                            for other in parts[n + 1:]:
                                # A line of words has air over its letters: a pixel of it may be a neighbour's.
                                apart = part["right"] <= other["left"] + .6 or other["right"] <= part["left"] + .6 or part["bottom"] <= other["top"] + 1.1 or other["bottom"] <= part["top"] + 1.1
                                assert apart, (where, one["id"], "one part over another", part, other)
                        assert all(part["whole"] for part in parts if part["is"] == "sn-advice"), (where, one["id"], "«take» is whole", parts)
                    tools = got["tools"]
                    for n, tool in enumerate(tools):
                        assert tool["whole"] and tool["at"]["left"] >= got["room"]["left"] - .6 and tool["at"]["right"] <= got["room"]["right"] + .6, (where, "a press of the head is whole in the step", tool)
                        for other in tools[n + 1:]:
                            assert tool["at"]["right"] <= other["at"]["left"] + .6 or tool["at"]["bottom"] <= other["at"]["top"] + .6 or other["at"]["right"] <= tool["at"]["left"] + .6 or other["at"]["bottom"] <= tool["at"]["top"] + .6, (where, "two presses", tool, other)
                    assert all(fact["label"] for fact in got["facts"]), (where, "the name of a fact is whole", got["facts"])
                page.eval("page.settings.discard ? page.settings.discard(document) : 0")


    def kv(self):
        """«KV cache type» is a list where its buttons do not fit the column, in the block of 1187 × 490 px, and seven buttons where they do, 1568 × 490. Which, is
        settled before the page is seen, whatever drew it, and anew when the window is made wider or narrower."""
        page, field = self.open(1980, 1000), json.dumps(self.at("kv-cache", ".sf-either"))
        said = lambda first="0": page.eval(f"(() => {{ {first}; const el = document.querySelector({field}); return [el.matches('.is-list'), [...el.querySelectorAll('.ui-seg-opt')].map((one) => one.textContent)]; }})()")
        for lang in self.LANGS:
            page.eval(f"page.setLang('{lang}').then(page.draw)")
            for block, as_list in ((self.DESK, True), (self.WIDE, False)):
                page.eval(f"page.block({block[0]}, {block[1]})")
                page.eval("page.saved('c1')")
                for drawn in ("0", "page.draw()", "page.patch()"):
                    assert said(drawn) == [as_list, [*MadeUp.KV, "—"]], (lang, block, drawn, said())
        for block, as_list in ((self.DESK, True), (self.WIDE, False), (self.DESK, True)):
            page.eval(f"page.block({block[0]}, {block[1]})")
            self.comes(f"document.querySelector({field}).matches('.is-list') === {json.dumps(as_list)}")
            assert said()[0] is as_list, ("the window is made another", block, said())

    def heads(self):
        """The name of a group stands over its rows for as long as one of them is under it, and lies over none of them."""
        page = self.open(1980, 1000)
        page.eval("page.block(1187, 490)")
        page.eval("page.saved('c1')")
        page.click(self.ALL)
        read = page.eval("""(() => { const box = document.querySelector("[data-setting-list]"), out = [];
          for (const row of box.querySelectorAll("[data-setting-row]")) {
            const over = row.closest("[data-setting-place]").querySelector(".setting-group-head").offsetHeight;
            box.scrollTop += row.getBoundingClientRect().top - box.getBoundingClientRect().top - over;
            const off = row.getBoundingClientRect().top - box.getBoundingClientRect().top - over;
            if (Math.abs(off) < 1) out.push([row.dataset.settingRow, row.closest("[data-setting-place]").dataset.settingPlace, ...page.head()]);
          } return out; })()""")
        assert len(read) > 60 and len({place for _id, place, *_seen in read}) > 8, ("a long table", len(read))
        assert not [one for one in read if one[1:] != [one[1]] * 3], ("the head of the group whose row is read", [one for one in read if one[1:] != [one[1]] * 3][:5])

    def command(self):
        """The command is the card's last line wherever the table is scrolled. A row under the mouse lights its own words in it, brought whole in sight, and gives
        them back; opened, the command takes 112 px at the most and no more than 24 % of the block."""
        page = self.open(1980, 1000)
        for lang in ("ru", "de", "ar"):
            page.eval(f"page.setLang('{lang}').then(page.draw)")
            for high in (490, 400):
                page.eval(f"page.block(1187, {high})")
                page.eval("page.saved('c1')")
                for part in (1, .5, 0):
                    got = page.eval(f"(() => {{ const box = document.querySelector('[data-setting-list]'); box.scrollTop = (box.scrollHeight - box.clientHeight) * {part}; return page.look(); }})()")
                    where, line = (lang, high, part), got["command"]["at"]
                    assert abs(line["top"] - got["list"]["bottom"]) < 1 and line["bottom"] <= got["stage"]["bottom"] and line["high"] < 40, (where, "right under what scrolls, in the block", line, got["list"], got["stage"])
                    assert got["command"]["says"].startswith("… --") and "/srv/engines" not in got["command"]["says"], (where, got["command"]["says"][:60])
                for name, words in (("batch", ["--batch-size 1024"]), ("kv-cache", ["--cache-type-k q8_0 --cache-type-v q8_0"])):
                    page.eval(f"document.querySelector({json.dumps(self.at(name))}).scrollIntoView({{ block: 'center' }})")
                    page.over(self.at(name, ".sr-name"))
                    got = self.look()["command"]
                    assert " ".join(one["says"] for one in got["lit"]) == words[0], (lang, high, name, got["lit"])
                    assert all(one["at"]["left"] >= got["at_code"]["left"] - .5 and one["at"]["right"] <= got["at_code"]["right"] + .5 for one in got["lit"]), (lang, high, name, "whole in sight", got["lit"], got["at_code"])
                    # A browser paints nothing of what it cut off by «…», wherever the line is scrolled after it: the words had their place and could not be read.
                    assert all(self.ink(one["at"]) > .08 for one in got["lit"]), (lang, high, name, "can be read", [self.ink(one["at"]) for one in got["lit"]])
                page.mouse(1, 1)
                assert not self.look()["command"]["lit"] and page.eval("document.querySelector('.setting-command-words').scrollLeft") == 0, (lang, high, "given back")
                page.click("[data-setting-command]")
                got = self.look()["command"]
                assert got["at_code"]["high"] <= min(112, .24 * high) + .5 and got["says"].startswith("/srv/engines/llama-server"), (lang, high, "opened", got["at_code"], got["says"][:60])
                assert page.eval("page.pressable('[data-setting-copy]')"), (lang, high, "it can be copied")
                assert got["at"]["bottom"] <= self.look()["stage"]["bottom"], (lang, high, "in the block still")
                page.click("[data-setting-command]")
                assert self.look()["command"]["at"]["high"] < 40, (lang, high, "folded again")


class HandsCases(Cases):
    """A saved build under a person's hands."""

    DISCARD, APPLY = "[data-cell-window-discard]", "[data-cell-window-apply]"

    def stands(self, build="c1"):
        self.page.eval(f"page.saved('{build}')")
        return self.page.eval("page.view()")

    def held(self):
        return self.page.eval("page.held()")

    def ways(self):
        """The step is the same whichever way it is opened: its node pressed, a link that names it, that page read anew, the build's menu on the board of this very
        page. The table can be edited at once, it opens on «Set», and nothing is said to be not applied."""
        plain, seen = self.page.url, {}
        page = self.open()
        page.eval("page.inspect('c1', 'quant')")
        page.click('[data-build-step="params"]')
        page.eval("page.quiet()")
        seen["the node"] = page.eval("page.view()")
        page = self.open()
        page.eval("page.details.open('c1', 'box', page.build)")
        page.eval("page.quiet()")
        seen["the board's menu"] = page.eval("page.view()")
        for way in ("a link", "the page read anew"):
            page.url = f"{plain}&cell=c1&tab=settings"
            page = self.open()
            page.eval("page.quiet()")
            seen[way] = page.eval("page.view()")
            assert page.eval("[page.build.inspected, page.build.inspectedStep, page.form.cellId()]")[::2] == ["c1", "c1"], (way, "the form is this build's", page.eval("page.form.cellId()"))
            assert not self.look()["foot"], (way, "nothing is not applied", self.look()["foot"])
        first = seen["the node"]
        assert first["tab"] == "set" and first["fields"] >= 18 and first["stars"] >= 19 and not first["says"] and first["command"].startswith("… --ctx-size 262144"), first
        for way, got in seen.items():
            assert got == first, (way, {key: (got[key], first[key]) for key in first if got[key] != first[key]})

    def reports(self):
        """A machine reports all the time a person is at the step. Whatever they have come to, it stays as it is: the rows and their values, the command, and the bar with
        «Discard» and «Apply»."""
        page = self.open()
        self.stands()
        press, field = (lambda what: lambda: page.click(what)), self.at("temperature", ".sf-box input")
        self.told(("as it is saved",),
                  ("a number changed", lambda: self.type(field, "1.5")),
                  ("two of them", press(self.at("parallel", '[data-setting-nudge="1"]'))),
                  ("every setting", press(self.ALL)),
                  ("a word in the search", press(".setting-find input"), lambda: self.keys_of("top")),
                  ("the search is over", press('[data-setting-tab="set"]')),
                  ("the whole command", press("[data-setting-command]")),
                  ("the engine's own fields", press("[data-cell-settings-fields]")),
                  ("back at the table", press(".setting-back button")),
                  ("the list of engine IDs", press("[data-cell-settings-picker]")),
                  ("the list is shut", press("[data-cell-settings-picker]")),
                  ("a value nobody takes", lambda: self.type(field, "9")),
                  ("nothing changed any more", press(self.DISCARD)),
                  ("a number changed again", lambda: self.type(field, "1.5")),
                  ("applied", press(self.APPLY), self.saved))
        assert self.look()["foot"]["says"].startswith("Сохранено"), self.look()["foot"]

    def slider(self):
        """The window drawn by the mouse while the machine reports and a command comes late: the hand stays in the hand, the number follows it, the table does not
        move. «Discard» brings everything back."""
        page = self.open()
        before, row = self.stands(), self.row("context")
        slide = json.dumps(self.at("context", ".sf-slide"))
        assert row["value"] == "" and not row["changed"] and row["line"] == "--ctx-size 262144", row
        page.eval(f"page.mark({slide})")
        at = page.eval(f"page.hand({slide})")
        assert abs(at["x"] - at["to"]) < 1 and "262 144" in at["says"], ("the model's own window is the last point", at)
        page.mouse(at["x"], at["y"])
        page.mouse(at["x"], at["y"], "mousePressed", button="left", buttons=1, clickCount=1)
        page.eval("page.late.on = true")
        values = []
        for part in range(1, 9):
            page.mouse(at["x"] - (at["to"] - at["from"]) * part / 12, at["y"], button="left", buttons=1)
            if part == 3:
                page.eval("page.report('c1', { note: 'the machine told of it' })")
            if part == 5:
                page.eval("page.let(); page.late.on = true")
                time.sleep(.3)
            now, said = page.eval(f"page.hand({slide})"), self.row("context")
            assert now["same"] and now["held"] and abs(now["y"] - at["y"]) < .5, (part, "the very same hand, where it was", now, at)
            values.append(said["value"])
            assert said["changed"] and said["note"] == "было 262 144", (part, said)
        page.mouse(at["x"] - (at["to"] - at["from"]) * 8 / 12, at["y"], "mouseReleased", button="left", clickCount=1)
        page.eval("page.let()")
        page.eval("page.quiet()")
        now = self.row("context")
        numbers = [int(one.replace(" ", "").replace("\u00a0", "")) for one in values]
        assert numbers == sorted(numbers, reverse=True) and len(set(numbers)) >= 4 and numbers[-1] in (4096, 8192, 16384, 32768, 65536), ("twice as few at a step", numbers)
        assert now["value"] == values[-1] and now["line"] == f"--ctx-size {numbers[-1]}", (now, numbers[-1])
        got = self.look()
        assert got["foot"] and "Не применено: Context window" in got["foot"]["says"] and f"--ctx-size {numbers[-1]}" in page.eval("document.querySelector('.setting-command-words').textContent"), got["foot"]
        assert page.eval("page.pressable('[data-cell-window-discard]') && page.pressable('[data-cell-window-apply]')"), "both are at hand"
        page.click(self.DISCARD)
        page.eval("page.quiet()")
        assert page.eval("page.view()") == before and self.row("context") == row and not self.look()["foot"], ("all as it was", self.row("context"), row)

    def pen_stroke(self, y, start, *points):
        self.page.mouse(start, y, "mousePressed", pointerType="pen", button="left", buttons=1, clickCount=1)
        for x in points:
            self.page.mouse(x, y, pointerType="pen", button="left", buttons=1)
        self.page.mouse(points[-1] if points else start, y, "mouseReleased", pointerType="pen", button="left", clickCount=1)
        self.quiet()
        return self.row("context")["line"]

    def pen(self):
        """A pen sets the window on the track and moves the thumb, including a stroke back to the point it started from (#772)."""
        self.open()
        self.stands()
        at = self.slide("context")
        middle = (at["from"] + at["to"]) / 2
        tap = self.pen_stroke(at["y"], middle)
        assert tap == "--ctx-size 32768", ("pen on the track", tap)
        at = self.slide("context")
        step = (at["x"] - at["from"]) / 6
        moved = self.pen_stroke(at["y"], at["x"], *(at["x"] - part * step for part in range(1, 5)))
        assert moved == "--ctx-size 8192", ("pen moved the thumb", moved)
        at = self.slide("context")
        back = self.pen_stroke(at["y"], at["x"], middle, at["x"])
        assert back == moved, ("pen came back", back)

    def finger(self):
        """A finger that scrolls the table from a slider changes no number, whatever stands there and wherever the keyboard is; one that is lifted from the slider, or goes along
        it, does. On a phone and on a tablet."""
        for window in self.TOUCHED:
            page = self.open(*window, touch=True)
            self.stands()
            self.unmoved(("nothing changed",),
                         ("a number changed, the caret in its field", lambda: self.type(self.at("batch", "input"), "777")),
                         ("a value taken away, the row under the hand", lambda: self.type(self.at("ubatch", "input"), "7"), lambda: page.key("Backspace", 8)))
            page.click(self.DISCARD)
            self.stops((window, "a saved build"), self.stands)
            for name in ("context", "temperature"):
                hand, stood = self.slide(name), self.row(name)
                self.taps(name, (hand["x"] - hand["from"]) / (hand["to"] - hand["from"]))
                assert {**self.row(name), "at": 0} == {**stood, "at": 0} and not self.look()["foot"], (window, "lifted from the hand itself, an empty field and a number", stood, self.row(name), self.look()["foot"])
            # The first touch after a gesture that scrolled: the table stands, and the command goes to the words of another row meanwhile.
            self.scrolls("context", -150)
            self.taps("temperature", .75)
            assert self.row("temperature")["value"] == "1.5" and self.row("temperature")["note"].startswith("было 0.7") and "Не применено: Temperature" in self.look()["foot"]["says"], (window, "lifted", self.row("temperature"), self.look()["foot"])
            self.draws("context", "from")
            assert self.row("context")["value"] == "4096" and self.held()["row"] == self.id("context"), (window, "drawn", self.row("context"), self.held())

    def advice(self):
        """The maker's advice taken by one press is in the field and in the command, and its count goes down; «×» takes the value away; «Discard» brings back what stood."""
        page = self.open()
        before, row = self.stands(), self.row("temperature")
        assert row["value"] == "0.7" and row["note"] == "совет модели 1.0 · взять", row
        page.click(self.at("temperature", ".sn-advice"))
        page.eval("page.quiet()")
        now = self.row("temperature")
        assert (now["value"], now["note"], now["line"]) == ("1.0", "было 0.7", "--temp 1.0"), now
        assert "СОВЕТ МОДЕЛИ 5, не взято 3" in [one["says"] for one in self.look()["facts"]], self.look()["facts"]
        assert self.held()["row"] == self.id("temperature"), ("the keyboard is in the row", self.held())
        page.over(self.at("temperature", ".sr-name"))
        page.click(self.at("temperature", ".sf-clear"))
        page.eval("page.quiet()")
        now = self.row("temperature")
        assert now["value"] == "" and now["note"].startswith("было 0.7") and "взять" in now["note"] and "--temp" not in page.eval("document.querySelector('.setting-command-words').textContent"), now
        page.click(self.DISCARD)
        page.eval("page.quiet()")
        assert page.eval("page.view()") == before and self.row("temperature") == row, ("all as it was", self.row("temperature"), row)

    def lists(self):
        """The list of a setting's variants opens over the page and is whole in the window; the machine's report does not shut it; a variant pressed is the value.
        Where the variants stand as buttons, a button does the same."""
        page = self.open(1980, 1000)
        page.eval("page.block(1187, 490)")
        self.stands()
        opened = lambda: page.eval("""(() => { const pop = [...document.querySelectorAll('.vc-pop')].find((one) => one.matches(':popover-open')); if (!pop) return null; const r = pop.getBoundingClientRect();
          return { in: r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight, says: [...pop.querySelectorAll('.vc-val')].map((one) => one.textContent), top: [...pop.querySelectorAll('.vc-opt')].map((one) => { const at = one.getBoundingClientRect(); return one.contains(document.elementFromPoint(at.left + 20, at.top + at.height / 2)); }) }; })()""")
        page.click(self.at("kv-cache", ".vc-toggle"))
        got = opened()
        assert got and got["in"] and got["says"] == ["не задано", *MadeUp.KV] and all(got["top"]), got
        page.eval("page.report('c1', { note: 'the machine told of it' })")
        assert opened() == got, ("the report leaves it open", opened())
        page.click(".vc-pop:popover-open .vc-opt:nth-of-type(6)")
        page.eval("page.quiet()")
        now = self.row("kv-cache")
        assert not opened() and now["value"] == "q4_0" and now["note"].startswith("было q8_0") and now["line"] == "--cache-type-k q4_0 --cache-type-v q4_0", (now, opened())
        page.eval("page.block(1568, 490)")
        self.comes(f"page.row('{self.id('kv-cache')}').pressed")
        assert self.row("kv-cache")["pressed"] == "q4_0", self.row("kv-cache")
        page.click(self.at("kv-cache", ".ui-seg-opt:nth-of-type(3)"))
        page.eval("page.quiet()")
        now = self.row("kv-cache")
        assert now["pressed"] == "q8_0" and not now["changed"] and not self.look()["foot"], now

    def star(self):
        """The star pressed by the key: the row goes to «Main» and comes back at the second press; the keyboard stays on that star, and what a person was reading
        stays under their eyes."""
        page = self.open()
        self.stands()
        name = "cache-ram"
        page.eval(f"document.querySelector({json.dumps(self.at(name))}).scrollIntoView({{ block: 'center' }})")
        near = f'[data-setting-row="{page.eval(f"document.querySelector({json.dumps(self.at(name))}).previousElementSibling.dataset.settingRow")}"]'
        page.eval(f"document.querySelector({json.dumps(self.at(name, '.cws-star'))}).focus({{ preventScroll: true }})")
        home, place = self.row(name)["place"], page.middle(near)[1]
        for starred, expected in ((True, "main"), (False, home)):
            page.key("Enter", 13)
            self.comes(f"page.stars.ids.length === {int(starred)} && page.row('{self.id(name)}').place === '{expected}'")
            got, held = self.row(name), self.held()
            assert got["place"] == expected and page.eval("page.stars.ids") == ([self.id(name)] if starred else []), (starred, got["place"], page.eval("page.stars.ids"))
            assert held["row"] == self.id(name) and page.eval("document.activeElement.matches('.cws-star')"), (starred, "the keyboard is on the star", held)
            assert abs(page.middle(near)[1] - place) < 1.5, (starred, "the rows over it stay where they were", page.middle(near)[1], place)

    def search(self):
        """A flag typed by real keys leaves the rows it is of, each in its own group; the caret stays in the search. «Set» ends the search."""
        page = self.open()
        before = self.stands()
        page.click(".setting-find input")
        self.keys_of("ctx")
        got = page.eval("page.view()")
        assert self.id("context") in got["rows"] and self.id("context-checkpoints") in got["rows"] and len(got["rows"]) < 12, got["rows"]
        assert self.row("context")["place"] != "main" and page.eval("document.activeElement.matches('.setting-find input') && document.activeElement.selectionStart === 3"), (self.row("context")["place"], self.held())
        page.click('[data-setting-tab="set"]')
        assert page.eval("page.view()") == before and page.eval("document.querySelector('.setting-find input').value") == "", "the search is over"
        page.click(".setting-find input")
        self.keys_of("zzz")
        assert "Ни одна настройка не подходит под «zzz»." in page.eval("document.querySelector('[data-setting-list]').innerText"), page.eval("document.querySelector('[data-setting-list]').innerText")

    def fields(self):
        """The engine's own fields stand in the table's place and give it back as it was: the tab, how far it was read, and the change not applied yet."""
        page = self.open()
        self.stands()
        self.type(self.at("temperature", ".sf-box input"), "1.5")
        page.click(self.ALL)
        page.eval("page.quiet()")
        page.eval("document.querySelector('[data-setting-list]').scrollTop = 700")
        before, read = page.eval("page.view()"), page.eval("document.querySelector('[data-setting-list]').scrollTop")
        page.click("[data-cell-settings-fields]")
        assert page.eval("[document.querySelector('[data-setting-room]').dataset.cwsHalf, document.querySelectorAll('[data-setting-row]').length]") == ["fields", 0], "the fields alone"
        assert "Temperature" in page.eval("document.querySelector('[data-setting-foot]').innerText"), "the change is still said"
        page.click(".setting-back button")
        page.eval("page.quiet()")
        assert page.eval("page.view()") == before and abs(page.eval("document.querySelector('[data-setting-list]').scrollTop") - read) < 2, ("as it was", page.eval("document.querySelector('[data-setting-list]').scrollTop"), read)
        assert self.row("temperature")["value"] == "1.5" and self.row("temperature")["changed"], self.row("temperature")

    def apply(self):
        """«Apply» keeps what was changed: the row is no longer yellow, the bar says that it is saved, and the keyboard is not thrown to the page."""
        page = self.open()
        self.stands()
        self.type(self.at("temperature", ".sf-box input"), "1.5")
        page.eval("page.quiet()")
        page.click(self.APPLY)
        self.saved()
        page.eval("page.quiet()")
        got, foot = self.row("temperature"), self.look()["foot"]
        assert not got["changed"] and got["value"] == "1.5" and page.eval("page.form.saves.length") == 1 and page.eval(f"page.server('c1').slotValues[{json.dumps(self.id('temperature'))}]") == "1.5", (got, page.eval("page.form.saves"))
        assert foot and foot["says"].startswith("Сохранено"), foot
        assert self.held()["step"] or self.held()["is"], ("the keyboard is in the step", self.held())

    def keys(self):
        """The whole step by the keyboard, down and back up, in the block of a computer's window and in a phone's: every star, field and press gets it once, and each
        is seen whole while it has it: no head, no command and no bar lies over it."""
        for window, touch, block in (((1980, 1000), False, self.DESK), ((393, 852), True, None)):
            page = self.open(*window, touch=touch)
            if block:
                page.eval(f"page.block({block[0]}, {block[1]})")
            page.eval("page.saved('c1')")
            self.type(self.at("parallel", ".sf-box input"), "2")
            page.eval("page.quiet()")
            page.eval("""(() => { const room = document.querySelector("[data-setting-room]"), foot = document.querySelector("[data-setting-foot]");
              page.stops = [...room.querySelectorAll("button, input, a[href], select, textarea, [tabindex='0']"), ...foot.querySelectorAll("button")].filter((el) => !el.disabled && el.tabIndex >= 0 && el.getClientRects().length && getComputedStyle(el).visibility !== "hidden"); page.stops[0].focus(); })()""")
            stops = page.eval("page.stops.length")
            assert stops > 60, (window, stops)
            for back in (False, True):
                for n in range(stops):
                    want = stops - 1 - n if back else n
                    got = page.eval("({ ...page.held(), n: page.stops.indexOf(document.activeElement) })")
                    assert got["n"] == want, (window, "back" if back else "down", "the next in order", want, got)
                    assert got["whole"], (window, "back" if back else "down", "seen whole", got)
                    if n < stops - 1:
                        page.key("Tab", 9, shift=back)


class FreshCases(Cases):
    """A new build: its sets as tiles, and what a hand does with them."""

    TILE = '.set-tile-press[data-t-id="params:{}"]'
    MORE = '[data-t="machine-build-set-menu"][data-t-id="{}"]'
    ACT = '[data-t="machine-build-set-act"][data-t-id="{}"]'

    def tile(self, key):
        return self.TILE.format(key)

    def taken(self):
        """The key of the set that stands taken, and what the tile of it says."""
        return [[one["id"].removeprefix("params:"), one["says"]] for one in self.look()["tiles"] if one["on"]]

    def gutter(self):
        """A classic scrollbar takes room even in a browser that usually draws it over the list."""
        page = self.open(1440, 970)
        page.eval("""document.head.appendChild(document.createElement("style")).textContent =
          ".setting-card > .setting-list { scrollbar-width: auto } .setting-list::-webkit-scrollbar { width: 11px }";
          page.build.sets = page.build.sets.filter(({ id }) => id !== "s-2")""")
        page.eval("page.fresh('set:s-1')")
        def geometry():
            return page.eval("""(() => {
              const list = document.querySelector(".setting-list");
              return [list.scrollHeight > list.clientHeight, list.clientWidth, list.firstChild.getBoundingClientRect().width];
            })()""")
        long = geometry()
        page.click(self.tile("cell:c2"))
        page.eval("page.quiet()")
        short = geometry()
        assert long[0] and not short[0] and long[1:] == short[1:], (long, short)

    def tiles(self):
        """Six tiles are one row in the block of a large window and two rows of three in that of a small one, all of one size; none of them, taken, moves a tile
        or a row of «Main», nor does the draft that a change makes."""
        page = self.open(1980, 1000)
        page.eval("page.build.sets = page.build.sets.filter(({ id }) => id !== 's-2')")
        for lang in self.LANGS:
            page.eval(f"page.setLang('{lang}').then(page.draw)")
            for block, rows in ((self.WIDE, [6]), (self.SMALL, [3, 3])):
                page.eval(f"page.block({block[0]}, {block[1]})")
                page.eval("page.fresh('')")
                got = self.look()
                tiles, main = got["tiles"], [(one["id"], one["at"]) for one in got["rows"] if one["main"]]
                tops = [round(one["at"]["top"]) for one in tiles]
                assert [tops.count(top) for top in sorted(set(tops))] == rows and len({(round(one["at"]["wide"]), round(one["at"]["high"])) for one in tiles}) == 1, (lang, block, [one["at"] for one in tiles])
                assert got["list"]["spread"] <= got["list"]["wide"], (lang, block, got["list"])
                for key in ("maker", "defaults", "set:s-1", "cell:c1", "cell:c2"):
                    page.click(self.tile(key))
                    page.mouse(1, 1)
                    now = self.look()
                    assert [one["at"] for one in now["tiles"]] == [one["at"] for one in tiles] and [(one["id"], one["at"]) for one in now["rows"] if one["main"]] == main, (lang, block, key, "nothing moves")
                    assert [one["id"] for one in now["tiles"] if one["on"]] == [f"params:{key}"], (lang, block, key)
                self.type(self.at("parallel", ".sf-box input"), "7")
                now = self.look()
                assert [one["at"] for one in now["tiles"]] == [one["at"] for one in tiles] and [one["id"] for one in now["tiles"] if one["on"]] == ["params:draft"], (lang, block, "the draft stands in its own place")

    def draft(self):
        """A number changed over a set is a draft of its own: the set keeps its number, another set may be tried, and the draft brings the change back."""
        page = self.open()
        page.eval("page.fresh('set:s-1')")
        self.type(self.at("context", ".sf-box input"), "131072")
        page.eval("page.quiet()")
        assert self.taken() == [["draft", ["Черновик", "из «262144» · изменено 1"]]], self.taken()
        assert self.row("context")["changed"] and self.row("context")["note"] == "было 262 144" and self.row("context")["line"] == "--ctx-size 131072", self.row("context")
        assert self.held()["row"] == self.id("context"), ("the caret stays in the field", self.held())
        foot = self.look()["foot"]
        assert foot and foot["says"].startswith("Изменено вами: Context window. Запуск возьмёт это и без сохранения."), foot
        page.click(self.tile("set:s-2"))
        page.eval("page.quiet()")
        assert self.taken()[0][0] == "set:s-2" and self.row("context")["value"] == "65 536" and not self.look()["foot"], (self.taken(), self.row("context"))
        page.click(self.tile("draft"))
        page.eval("page.quiet()")
        assert self.taken()[0][0] == "draft" and self.row("context")["value"] == "131 072", (self.taken(), self.row("context"))
        page.over(self.tile("draft"))
        page.click(self.MORE.format("draft"))
        page.click(self.ACT.format("draft:discard"))
        page.eval("page.quiet()")
        assert self.taken()[0][0] == "set:s-1" and self.row("context")["value"] == "262 144" and not self.row("context")["changed"] and not self.look()["foot"], (self.taken(), self.row("context"))
        assert "правок нет" in " ".join(self.look()["tiles"][-1]["says"]), self.look()["tiles"][-1]

    def held(self):
        return self.page.eval("page.held()")

    def reports(self):
        """The machine reports while a set is chosen and changed: the tiles, the rows, the command and the bar of what was changed stay as they are."""
        page = self.open()
        page.eval("page.fresh('')")
        press, field = (lambda what: lambda: page.click(what)), self.at("context", ".sf-box input")
        self.told(("nothing chosen",),
                  ("a set", press(self.tile("set:s-1"))),
                  ("a number changed over it", lambda: self.type(field, "131072")),
                  ("every setting", press(self.ALL)),
                  ("a word in the search", press(".setting-find input"), lambda: self.keys_of("top")),
                  ("the search is over", press('[data-setting-tab="set"]')),
                  ("the whole command", press("[data-setting-command]")),
                  ("a value nobody takes", lambda: self.type(self.at("temperature", ".sf-box input"), "9")),
                  ("another set", press(self.tile("maker"))),
                  ("the draft again", press(self.tile("draft"))))
        assert self.look()["foot"]["says"].startswith("Изменено вами"), self.look()["foot"]

    def ride(self):
        """A long name of a set is one line cut by «…», on its tile, in the row of facts and at the left; under the mouse it goes to its last letter and back. With
        less motion asked for it stands still."""
        for still in (False, True):
            page = self.open(still=still)
            page.eval("page.fresh('set:s-2')")
            for name in (self.tile("set:s-2") + " .launch-path-line", ".set-fact .launch-path-line", '[data-build-step="params"] .launch-path-line'):
                assert page.eval(f"(() => {{ const el = document.querySelector({json.dumps(name)}); return el.firstElementChild.scrollWidth > el.clientWidth + 1 && el.offsetHeight < 24; }})()"), (still, name, "a long name in one line")
                page.mouse(1, 1)
                time.sleep(.05)
                assert page.eval(f"page.rides({json.dumps(name)})") is None, (still, name, "it stands while nobody points at it")
                page.over(name)
                if still:
                    time.sleep(.1)
                else:
                    self.comes(f"document.querySelector({json.dumps(name)}).getAnimations({{ subtree: true }}).length")
                got = page.eval(f"page.rides({json.dumps(name)})")
                assert got is None if still else got and got["from"] > 20 and abs(got["to"]) < 1, (still, name, "its last letter comes to the edge", got)

    def menu(self):
        """«⋯» of a tile is seen under the mouse, with the keyboard, and on the tile that is taken; its list is whole in the window and Escape gives the keyboard back."""
        for window, block in (((1980, 1000), self.WIDE), ((1024, 768), None)):
            page = self.open(*window)
            if block:
                page.eval(f"page.block({block[0]}, {block[1]})")
            page.eval("page.fresh('set:s-1')")
            page.mouse(1, 1)
            shown = lambda key: page.eval(f"getComputedStyle(document.querySelector({json.dumps(self.MORE.format(key))})).opacity") == "1"
            assert shown("set:s-1") and not shown("maker") and not shown("set:s-2"), (window, "on the tile that is taken")
            page.over(self.tile("set:s-2"))
            assert shown("set:s-2"), (window, "under the mouse")
            page.mouse(1, 1)
            for key, items in (("maker", ["Изменить набор", "Текст производителя", "Переименовать"]), ("set:s-2", ["Переименовать", "Изменить набор", "Удалить"]), ("cell:c2", ["Сохранить как набор…", "Переименовать"])):
                page.eval(f"document.querySelector({json.dumps(self.tile(key))}).focus()")
                page.key("Tab", 9)
                assert shown(key) and page.eval(f"document.activeElement === document.querySelector({json.dumps(self.MORE.format(key))})"), (window, key, "the next stop after the tile", self.held())
                page.key("Enter", 13)
                got = page.eval("page.menu()")
                assert got and [one["says"] for one in got["items"]] == items and all(one["top"] for one in got["items"]), (window, key, got)
                assert got["at"]["left"] >= 0 and got["at"]["right"] <= window[0] and got["at"]["bottom"] <= window[1], (window, key, "whole in the window", got["at"])
                page.key("Escape", 27)
                assert not page.eval("page.menu()") and page.eval(f"document.activeElement === document.querySelector({json.dumps(self.MORE.format(key))})"), (window, key, "back on its button", self.held())

    def carried(self):
        """A tile taken by the mouse and let go over the path is the set taken; its copy under the pointer looks as it does."""
        page = self.open()
        page.eval("page.fresh('')")
        before = next(one for one in self.look()["tiles"] if one["id"] == "params:set:s-2")
        x, y = page.middle(self.tile("set:s-2"))
        page.mouse(x, y)
        page.mouse(x, y, "mousePressed", button="left", clickCount=1)
        to = page.middle("[data-build-rail]")
        for part in (.05, .5, 1):
            page.mouse(x + (to[0] - x) * part, y + (to[1] - y) * part, buttons=1)
        ghost = page.eval("""(() => { const el = document.querySelector(".machine-build-ghost"); return el && { says: [...el.children].map((one) => one.textContent.trim()), size: [el.offsetWidth, el.offsetHeight], over: document.querySelector("[data-build-rail]").classList.contains("is-over") }; })()""")
        assert ghost and ghost["over"] and [one for one in ghost["says"] if one] == before["says"] and abs(ghost["size"][0] - before["at"]["wide"]) < 1.5 and abs(ghost["size"][1] - before["at"]["high"]) < 1.5, (ghost, before)
        page.mouse(*to, "mouseReleased", button="left", clickCount=1)
        page.eval("page.quiet()")
        assert self.taken()[0][0] == "set:s-2" and page.eval("page.build.step") == "params" and not page.eval("!!document.querySelector('.machine-build-ghost')"), (self.taken(), page.eval("page.build.step"))

    def finger(self):
        """A phone: two tiles beside one another, «⋯» always there, nothing to scroll sideways; a tile taken and a number drawn by a finger."""
        for lang in self.LANGS:
            page = self.open(393, 852, lang=lang, touch=True)
            page.eval("page.fresh('')")
            got = self.look()
            tops = [round(one["at"]["top"]) for one in got["tiles"]]
            assert max(tops.count(top) for top in tops) == 2 and got["list"]["spread"] <= got["list"]["wide"] and page.eval("document.documentElement.scrollWidth") <= 393, (lang, tops, got["list"])
            assert page.eval("[...document.querySelectorAll('.set-tile > .ui-menu > .ui-btn')].every((one) => getComputedStyle(one).opacity === '1')"), (lang, "«⋯» is always there")
        page.tap(self.tile("set:s-1"))
        page.eval("page.quiet()")
        assert self.taken()[0][0] == "set:s-1", self.taken()
        self.draws("temperature", "to")
        assert self.row("temperature")["value"] == "2" and self.taken()[0][0] == "draft", (self.row("temperature"), self.taken())

    def scroll(self):
        """A finger that scrolls the table from a slider makes no draft, and spoils none: neither the one that stands nor the one that waits on its tile while another set stands. One
        lifted from the slider makes it. On a phone and on a tablet."""
        for window in self.TOUCHED:
            page = self.open(*window, touch=True)
            page.eval("page.fresh('')")
            self.unmoved(("nothing chosen",),
                         ("a set", lambda: page.tap(self.tile("set:s-1"))),
                         ("a draft, the caret in its field", lambda: self.type(self.at("temperature", ".sf-box input"), "1.5")),
                         ("another set, the draft waits", lambda: page.tap(self.tile("set:s-2"))))
            self.stops((window, "a new build, another set, the draft waits"), lambda: page.eval("page.fresh('set:s-1')"),
                       lambda: self.type(self.at("temperature", ".sf-box input"), "1.5"), lambda: page.tap(self.tile("set:s-2")))
            assert self.taken()[0][0] == "set:s-2" and "изменено 1" in " ".join(self.look()["tiles"][-1]["says"]), (window, self.taken(), self.look()["tiles"][-1])
            page.tap(self.tile("draft"))
            self.taps("context", 0)
            assert self.row("context")["value"] == "4096" and self.taken() == [["draft", ["Черновик", "из «262144» · изменено 2"]]], (window, "lifted", self.row("context"), self.taken())

    def ceiling(self):
        """The memory a start may take is asked anew after every change: its words come and go, and the search and the presses beside them stay where they are."""
        page = self.open(1980, 1000)
        for block in (self.WIDE, self.DESK):
            page.eval(f"page.block({block[0]}, {block[1]})")
            page.eval("page.fresh('set:s-1')")
            before = [one["at"] for one in self.look()["tools"]]
            page.eval("(page.weighs = new Promise((done) => { page.weighed = done; }), 0)")
            self.type(self.at("parallel", ".sf-box input"), "3")
            self.comes("document.querySelector('[data-t-id=\"ceiling\"][data-t-state=\"asking\"]')")
            asked = self.look()
            assert any("считается" in one["says"] for one in asked["facts"]), (block, asked["facts"])
            assert [one["at"] for one in asked["tools"]][:3] == before[:3], (block, "while it is asked", asked["tools"], before)
            page.eval("page.weighed(); page.weighs = null")
            page.eval("page.quiet()")
            now = self.look()
            assert any("46 ГиБ" in one["says"] for one in now["facts"]) and [one["at"] for one in now["tools"]][:3] == before[:3], (block, now["facts"], now["tools"])


class StepRunner(Runner):
    NAME = "settings step"
    CASES = {"table": (TableCases, ("nine", "columns", "kv", "heads", "command")),
             "hands": (HandsCases, ("ways", "reports", "slider", "pen", "finger", "advice", "lists", "star", "search", "fields", "apply", "keys")),
             "fresh": (FreshCases, ("gutter", "tiles", "draft", "reports", "ride", "menu", "carried", "finger", "scroll", "ceiling"))}

    @staticmethod
    def page():
        return MadeUp().html() + PAGE + SETTINGS


if __name__ == "__main__":
    asked = argparse.ArgumentParser()
    asked.add_argument("--only", default="")
    asked.add_argument("--shots", type=Path)
    said = asked.parse_args()
    sys.exit(StepRunner().run(said.only, said.shots))
