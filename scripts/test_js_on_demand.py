#!/usr/bin/env python3
"""On-demand group readings, assembly membership and the machine's group controls.

The tests use the real modules in Node. They cover queue reasons on Routing,
assembly membership and start refusals, and the machine's rendering and group
switch against the controller's frozen answers. The small HTML parser presses
buttons the page actually draws.

Run: python3 scripts/test_js_on_demand.py
"""
import json
import sys

from _contract import Contract
from _js_pins import run as js_run

# When a resident of a card may give it up: ONE table for the controller's rule (`rules::on_demand::Stay`) and the strip's copy of it.
STAY = Contract.table("on_demand_stay")["stay"]

PREAMBLE = r"""
import "./_js_globals.mjs";   // the browser globals every other snapshot imports first: the graph below reaches canvas.js, which binds window on import
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
// The module ends with its one singleton `ON_DEMAND`, made when it is imported, and the singleton asks for `document` — in the browser
// the page's own, here the empty one of the stand: every view of a pin gets its own doc, and nothing is painted before a pin asks for it.
globalThis.document ||= { querySelector: () => null, querySelectorAll: () => [], addEventListener: () => {}, createElement: () => ({ setAttribute: () => {} }) };
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const { ACTIVITY_SEEN: BEAT } = await j("topology-activity.js");
const I = await j("i18n.js");
const D = await j("i18n-data.js");
const st = await j("state.js");
const { OnDemand, OnDemandGroup, OnDemandWaits, OnDemandSwap } = await j("on-demand.js");
const { OnDemandCellRow, OnDemandRefusal } = await j("on-demand-cell.js");
const { OnDemandView } = await j("on-demand-view.js");
const { RackLegend } = await j("ui-parts.js");
const { machineHeadOf, machineSideHtml } = await j("topology-nodes.js");
const t = (key, vars) => I.t(key, vars);
const strip = (html) => String(html).replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();

// The clock of every reading: 1000 s, as the pool board's stand keeps it (test_js_pool_board.py).
const NOW = 1000;
const nowMs = NOW * 1000;

// ─────────────────────────────── one machine, as its scout reports it and the group's answer describes it
const NODE = {
  id: "hotel", name: "sabre",
  gpus: [{ index: 0, name: "RTX 5090" }, { index: 1, name: "RTX 5090" }],
  servers: [{ cellId: "c1", phase: "running", model: "sierra/Flash-Next-UD-Q4_K_XL.gguf" },
            { cellId: "c2", phase: "stopped", model: "inkling/Mini-Next-FP8.gguf" },
            { cellId: "c3", phase: "stopped", model: "qwen/Flash-Next-UD-Q4_K_XL.gguf" }],
};
const MEASURED = { state: "measured", healthSeconds: 29.5, at: 900 };
const UNMEASURED = { state: "unmeasured" };
const STALE = { state: "stale", healthSeconds: 42.6, at: 800 };
const cell = (id, name, over = {}) => ({ cellId: id, output: "mm:" + id, name, lastRun: UNMEASURED, mark: "held", queue: null, waits: null, ...over });
const group = (over = {}) => ({
  id: "g1a2b3c4d", hostId: "hotel", cards: [1], sliceMinutes: 5, waitSeconds: 10, createdAt: 1000,
  cells: [cell("c1", "Flash-Basalt", { mark: "open", lastRun: MEASURED }),
          cell("c2", "Mini-Q4", { queue: { waiting: 3, waitingSince: 870, running: 1, lastDoneAt: 880 }, waits: { reason: "no-room", card: 1 } }),
          cell("c3", "Flash-FP8", { lastRun: STALE, queue: { waiting: 0, waitingSince: null, running: 0, lastDoneAt: 890 }, waits: { reason: "behind", first: "c2" } })],
  switch: { state: "steady", holders: [{ cellId: "c1", since: 800 }], next: null, since: null, history: [] }, ...over,
});
const answer = (groups) => ({ ok: true, groups: groups || [] });
// The swap strip of #743 (Routing, the panel of a model): qwen4 holds GPU 1 since `since`, qwen3.8 waits for it, as on the live caravan of
// 2026-12-22. A run measured with its figures: the rule lets only such a resident give its place up (`Stay::free_at`).
const RUN = { state: "measured", at: 700, healthSeconds: 23.7, vramMiB: [{ card: 1, mib: 20480 }], ramMiB: 4096 };
const swapGroup = ({ slice = 5, since = 892, holder = {}, waiting = {}, other = {}, more = [], holders = null, lanes = null, ...over } = {}) => new OnDemandGroup(group({
  sliceMinutes: slice,
  cells: [cell("c1", "qwen4", { mark: "open", lastRun: RUN, queue: { waiting: 0, waitingSince: null, running: 1, lastDoneAt: 990 }, ...holder }),
          cell("c2", "qwen3.8", { lastRun: RUN, queue: { waiting: 1, waitingSince: 960, running: 0, lastDoneAt: null }, waits: { reason: "no-room", card: 1 }, ...waiting }),
          cell("c4", "gemma", { mark: "open", lastRun: RUN, queue: { waiting: 0, waitingSince: null, running: 1, lastDoneAt: 900 }, ...other }), ...more],
  switch: { state: "steady", holders: holders || [{ cellId: "c1", since }], next: null, since: null, history: [], ...(lanes ? { lanes } : {}) },
  ...over }), NOW);
// What the strip says of the waiting qwen3.8: its phase, its head (the words a reader sees and its name for the screen reader) and its
// parts — each its look, its words and how much of it is filled (null: no fill, its length is not known). null — no strip.
const idle = (lastDoneAt) => ({ queue: { waiting: 0, waitingSince: null, running: 0, lastDoneAt } });
const swapSaid = (g, id = "c2") => { const s = OnDemandSwap.of(g, g.member(id)); return s && [s.phase, s.head, s.parts.map((p) => [p.look, p.words, p.fill])]; };
// A group of two cards (review of !1221): qwen4 came onto GPU 0 at `c1` and answers, gemma came onto GPU 1 at `c4` and is quiet since 900.
// The controller names the lowest busy card in `waits` whichever card frees first (`Course::of`), and says in `cardFit.takes` the cards that
// take the waiting qwen3.8.
const laneOf = (card, cellId, since, over = {}) => ({ card, state: "steady", holders: [{ cellId, since }], next: null, since: null, ...over });
const twoCards = ({ c1 = 990, c4 = 730, fit = { takes: [1, 0] }, lane1 = {}, waiting = {}, ...over } = {}) => swapGroup({ cards: [0, 1], other: idle(900),
  lanes: [laneOf(0, "c1", c1), laneOf(1, "c4", c4, lane1)], waiting: { waits: { reason: "no-room", card: 0 }, ...(fit ? { cardFit: fit } : {}), ...waiting }, ...over });
const reading = (shown, now = NOW) => OnDemand.of(answer(shown), now);
const groupsOf = (shown, now = NOW) => reading(shown, now).forHost("hotel");
// The machine as the controller's topology answer gives it, with the last refused start of some assemblies (issue #360, the controller's #346):
// `refusals` maps an assembly's id to its `startRefusal` — a record, or null for «no refusal»; an assembly not in the map has no such field at
// all, as on a controller of before #346.
const nodeWith = (refusals = {}) => ({ ...NODE, servers: NODE.servers.map((one) => (one.cellId in refusals ? { ...one, startRefusal: refusals[one.cellId] } : one)) });
// What the controller keeps (rust/crates/admin/src/fleet/start_refusal.rs): the refusal's own answer, `{error, key, params}`, and `at`.
const HELD = { error: "c1 would start on GPU 1", key: "onDemandStartHeld", params: { cell: "c1", cards: "GPU 1", group: "g1a2b3c4d" }, at: 900 };
const GROUP_OFF = { error: "c2 is in the group, which is off", key: "onDemandStartGroupOff", params: { cell: "c2", group: "g1a2b3c4d" }, at: 900 };

// Parse the markup the page draws so the press has to find a real button.
const VOID = new Set(["input", "img", "br", "hr", "meta", "link"]);
const entity = (text) => String(text).replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&");
const parse = (html) => {
  const roots = [];
  const stack = [];
  for (const m of String(html).matchAll(/<([a-z0-9]+)((?:\s+[\w-]+(?:="[^"]*")?)*)\s*(\/?)>|<\/([a-z0-9]+)>|([^<]+)/g)) {
    if (m[5] !== undefined) {
      const last = stack[stack.length - 1];
      if (last) last.text = (last.text || "") + entity(m[5]);
      continue;
    }
    if (m[4]) {
      for (let i = stack.length - 1; i >= 0; i -= 1) if (stack[i].tag === m[4]) { stack.length = i; break; }
      continue;
    }
    const one = el(m[1]);
    for (const a of (m[2].match(/([\w-]+)(?:="([^"]*)")?/g) || [])) {
      const pair = /^([\w-]+)(?:="([^"]*)")?$/.exec(a);
      one.setAttribute(pair[1], pair[2] === undefined ? "" : entity(pair[2]));
    }
    (stack.length ? stack[stack.length - 1].children : roots).push(one);
    one.parent = stack.length ? stack[stack.length - 1] : null;
    if (m[3] !== "/" && !VOID.has(m[1])) stack.push(one);
  }
  return roots;
};
const el = (tag = "div", attrs = {}) => {
  const one = {
    tag, attrs, children: [], parent: null, text: "", markup: "",
    setAttribute(name, value) { this.attrs[name] = String(value); },
    getAttribute(name) { return Object.prototype.hasOwnProperty.call(this.attrs, name) ? this.attrs[name] : null; },
    has(sel) { const m = /^\[([\w-]+)(?:="([^"]*)")?\]$/.exec(sel); return !!m && this.getAttribute(m[1]) !== null && (m[2] === undefined || this.getAttribute(m[1]) === m[2]); },
    matches(sel) { if (/^[a-z0-9]+$/.test(sel)) return this.tag === sel; const m = /^\[([\w-]+)(?:="([^"]*)")?\]$/.exec(sel); if (!m) throw new Error(`the stand reads a tag, [attr] and [attr="value"], not ${sel}`); return this.getAttribute(m[1]) !== null && (m[2] === undefined || this.getAttribute(m[1]) === m[2]); },
    // Up the tree the button stands in, as the browser's closest(): a handler that looks for an attribute the markup does not carry
    // finds nothing here either, which is the whole point of pressing what was drawn.
    closest(sel) { for (const part of String(sel).split(",")) for (let one = this; one; one = one.parent) if (one.matches(part.trim())) return one; return null; },
    get dataset() { const said = {}; for (const [name, value] of Object.entries(this.attrs)) if (name.startsWith("data-")) said[name.slice(5).replace(/-(\w)/g, (_, c) => c.toUpperCase())] = value; return said; },
    querySelector(sel) { return this.querySelectorAll(sel)[0] || null; },
    querySelectorAll(sel) {
      const attr = /^\[([\w-]+)(?:="([^"]*)")?\]$/.exec(sel);
      if (!attr && !/^[a-z0-9]+$/.test(sel)) throw new Error(`the stand reads a tag, [attr] and [attr="value"], not ${sel}`);
      const found = [];
      const matches = attr ? (node) => node.has(sel) : (node) => node.tag === sel;
      if (matches(this)) found.push(this);
      for (const child of this.children) found.push(...child.querySelectorAll(sel));
      return found;
    },
  };
  Object.defineProperty(one, "innerHTML", { get: () => one.markup, set: (markup) => { one.markup = markup; one.children = parse(markup).map((child) => (child.parent = one, child)); } });
  for (const [name, value] of Object.entries(attrs)) one.setAttribute(name, value);
  return one;
};
const textOf = (node) => Array.isArray(node)
  ? node.map(textOf).join(" ").replace(/\s+/g, " ").trim()
  : `${node.text || ""} ${node.children.map(textOf).join(" ")}`.replace(/\s+/g, " ").trim();
// A press happens on what the code drew: the pin finds the button in the markup the screen wrote and fires on it. A target made up by
// the pin answers whatever selector the code asks for, and a button whose press the handler cannot find passes (the live board found
// one on 2026-11-30: «Собрать группу» carried its `data-t` hook but not the attribute the view listens for, and did nothing).
const hit = (root, sel) => { const one = root.querySelector(sel); if (!one) throw new Error(`the page draws no ${sel} to press`); return one; };

const page = (over = {}) => {
  const listeners = new Map();
  const doc = {
    addEventListener: (type, fn) => listeners.set(type, fn),
    fire: (type, event) => listeners.get(type)(event),
  };
  const log = { writes: [], asks: [], refreshed: 0, redrawn: 0, refuse: over.refuse };
  const view = new OnDemandView({
    doc, read: () => st.ui.latestOnDemand, admin: () => !over.viewer, node: () => (over.noNode ? null : over.node || NODE),
    write: async (path, body) => {
      log.writes.push([path, body]);
      if (log.refuse) throw new Error(String(log.refuse));
      if (log.gate) await log.gate;
      const said = { ok: true, group: group() };
      return path.endsWith("/group/remove") ? { ...said, stopped: over.stopped || { ok: true } } : said;
    },
    ask: async (words) => { log.asks.push(words); return !over.refuseAsk; },
    refresh: async () => { log.refreshed += 1; },
    redraw: () => { log.redrawn += 1; },
  });
  view.bind(doc);
  return { doc, view, log };
};
// A write the code started and did not await (a button's press): the pin lets it finish before reading the log.
const settle = () => new Promise((done) => setImmediate(done));
// Each pin starts with no reading or monitor listeners.
const reset = () => {
  st.ui.latestOnDemand = undefined;
  st.ui.accountRole = "";
  st.setState(null);
  st.setTopology(null);
  BEAT.clear();
};
const frozen = readFileSync(new URL("../tests/frozen/admin.jsonl", import.meta.url), "utf8").trim().split("\n").map((line) => JSON.parse(line));
const recorded = (key) => frozen.find((row) => row.key === key).said.json;
"""

PINS = [
    ("wait_reasons", '',
     '''(() => { const names = (id) => ({ c1: "Flash-Basalt", c2: "Mini-Q4" })[id] || "?";
        const w = (reason, over = {}) => OnDemandWaits.words({ reason, ...over }, names);
        return { failed: w("failed", { error: "no room on the card" }), starting: w("starting", { expectSeconds: 29.5 }),
          startingNo: w("starting", { expectSeconds: null }), draining: w("draining", { holder: "c1" }), leaving: w("leaving", { next: "c2" }),
          behind: w("behind", { first: "c1" }), free: w("free", { expectSeconds: 47 }), freeNo: w("free", {}),
          noRoom: w("no-room", { card: 0 }), noCard: w("no-room", { card: null }),
          unknown: w("teleport"), none: w(null), noReason: w(undefined), noNames: w("draining", { holder: "cX" }) }; })()''',
     '''{"failed": {"key": "onDemandWhyFailed", "vars": {"why": "no room on the card"}},
        "starting": {"key": "onDemandWhyStarting", "vars": {"time": "≈30 s"}},
        "startingNo": {"key": "onDemandWhyStartingNoTime", "vars": {}},
        "draining": {"key": "onDemandWhyDraining", "vars": {"name": "Flash-Basalt"}},
        "leaving": {"key": "onDemandWhyLeaving", "vars": {"name": "Mini-Q4"}},
        "behind": {"key": "onDemandWhyBehind", "vars": {"name": "Flash-Basalt"}},
        "free": {"key": "onDemandWhyFree", "vars": {"time": "≈47 s"}},
        "freeNo": {"key": "onDemandWhyFreeNoTime", "vars": {}},
        "noRoom": {"key": "onDemandWhyNoRoom", "vars": {"card": 0}},
        "noCard": {"key": "onDemandWhyNoRoomNoCard", "vars": {}},
        "unknown": {"key": "onDemandWhyUnknown", "vars": {"reason": "teleport"}},
        "none": null, "noReason": null, "noNames": {"key": "onDemandWhyDraining", "vars": {"name": "?"}}}''',
     "известные причины названы. Без номера карты или оценки старта фраза обходится без них. Неизвестная причина показана как пришла. "
     "При отсутствии причины возвращается null"),

    ("waits_how_an_estimate_reads", '',
     '[OnDemandWaits.approx(29.5), OnDemandWaits.approx(0), OnDemandWaits.approx(null), OnDemandWaits.approx(-5)]',
     '["≈30 s", "", "", ""]',
     "старт называется оценкой с тильдой. Без оценки функция возвращает пустую строку"),

    ("waits_time_words_carry_no_second_tilde", '',
     """await (async () => { const fs = await import("node:fs"); const { pathToFileURL } = await import("node:url");
        const dir = process.env.JS_ROOT + "/i18n/";
        const keys = ["onDemandWhyStarting", "onDemandWhyFree", "onDemandListStart", "onDemandListStartStale", "onDemandSwapLoading", "onDemandSwapLoadPart"];
        const doubled = [];
        for (const file of fs.readdirSync(dir).filter((f) => f.endsWith(".js")).sort()) {
          const words = (await import(pathToFileURL(dir + file).href)).default;
          const lang = file.slice(0, -3);
          for (const key of keys) if (String(words?.[key] ?? "").includes("\u2248")) doubled.push(lang + "." + key);
        }
        return doubled; })()""",
     "[]",
     "ни один из шести ключей времени не добавляет своего знака приближения: его ставит одна `OnDemandWaits.approx`, а словарь "
     "дописывал второй, и строка писала «стартует: ≈≈30 с» (#592). Пин обходит все словари каталога, поэтому и новый язык попадётся"),

    ("swap_strip_counts_down_the_group_slice", '',
     '''({ five: swapSaid(swapGroup({ slice: 5, since: 892 })), two: swapSaid(swapGroup({ slice: 2, since: 892 })),
         twoLater: swapSaid(swapGroup({ slice: 2, since: 950 })), clockLater: swapSaid(new OnDemandGroup(swapGroup({ slice: 2, since: 950 }).raw, NOW + 1)) })''',
     '''{"five": ["slice", "Swap on GPU 1 · not sooner than in 3:12",
                  [["slice", "qwen4 on the card 1:48 of 5:00", 36], ["answer", "qwen4 answers", null], ["load", "loading ≈24 s", null]]],
        "two": ["slice", "Swap on GPU 1 · not sooner than in 0:12",
                [["slice", "qwen4 on the card 1:48 of 2:00", 90], ["answer", "qwen4 answers", null], ["load", "loading ≈24 s", null]]],
        "twoLater": ["slice", "Swap on GPU 1 · not sooner than in 1:10",
                     [["slice", "qwen4 on the card 0:50 of 2:00", 41.7], ["answer", "qwen4 answers", null], ["load", "loading ≈24 s", null]]],
        "clockLater": ["slice", "Swap on GPU 1 · not sooner than in 1:09",
                       [["slice", "qwen4 on the card 0:51 of 2:00", 42.5], ["answer", "qwen4 answers", null], ["load", "loading ≈24 s", null]]]}''',
     "#743: пока идёт отрезок, полоса пишет «не раньше чем через M:SS»: конец отрезка — приход qwen4 на карту (`holders[].since`) плюс поле "
     "группы «Отрезок, мин» (`sliceMinutes`), как в `CardShare::step`. Отрезок 5 и 2 мин при одном приходе дают 3:12 и 0:12; секунда часов страницы "
     "убавляет отсчёт на секунду. negative: постоянные 5 мин вместо поля дают 3:12 и при отрезке 2 мин"),

    ("swap_strip_after_the_slice_names_the_holder_without_time", '',
     '''(() => { const draining = { reason: "draining", card: 1, holder: "c1", since: 990, why: "no-room", expectSeconds: 23.7 };
        const lanes = [{ card: 1, state: "draining", holders: [{ cellId: "c1", since: 600 }], next: "c2", since: 990 }];
        const passed = swapSaid(swapGroup({ since: 600 })), quiet = swapSaid(swapGroup({ since: 600, holder: idle(995) }));
        const drain = swapSaid(swapGroup({ waiting: { waits: draining }, lanes }));
        return { passed, quiet, drain, clock: [passed, quiet, drain].map((said) => /\\d:\\d\\d/.test(said[1])) }; })()''',
     '''{"passed": ["answer", "Swap on GPU 1 · after qwen4 answers and 10 s of quiet",
                    [["slice", "slice of 5:00 over", 100], ["answer", "qwen4 answers", null], ["load", "loading ≈24 s", null]]],
        "quiet": ["answer", "Swap on GPU 1 · after qwen4 answers and 10 s of quiet",
                   [["slice", "slice of 5:00 over", 100], ["answer", "qwen4 answers", null], ["load", "loading ≈24 s", null]]],
        "drain": ["answer", "Swap on GPU 1 · after qwen4 answers",
                   [["slice", "slice of 5:00 over", 100], ["answer", "qwen4 answers", null], ["load", "loading ≈24 s", null]]],
        "clock": [false, false, false]}''',
     "#743, #744: отрезок прошёл — карта переходит только после ответа qwen4 и паузы её агента, конец ответа заранее неизвестен: полоса пишет "
     "«после ответа qwen4 и 10 с тишины» без отсчёта, отвечает qwen4 или пауза уже идёт (последний ответ 5 с назад). Контроллер уже решил "
     "перестановку (`draining`: qwen4 доводит ответы) — паузы он больше не ждёт, и полоса пишет «после ответа qwen4»"),

    ("swap_strip_says_the_pause_the_group_asks_for", '',
     '''[0, 45, 90].map((waitSeconds) => swapSaid(swapGroup({ since: 600, waitSeconds }))[1])''',
     '''["Swap on GPU 1 · after qwen4 answers", "Swap on GPU 1 · after qwen4 answers and 45 s of quiet",
        "Swap on GPU 1 · after qwen4 answers and 1:30 of quiet"]''',
     "#744: пауза в словах полосы — поле группы «Ждать своего агента, с» (`waitSeconds`), а не постоянные 10 с: 0 — о паузе ни слова, "
     "45 — «45 с тишины», 90 — «1:30 тишины»"),

    ("swap_strip_counts_by_the_table_of_the_controller_s_rule",
     "const cellOf = ({ running, waitingSince, lastDone, cardMiB, ramMiB }) => cell(\"c1\", \"qwen4\", {"
     " lastRun: { ...RUN, vramMiB: cardMiB === null ? [] : [{ card: 1, mib: cardMiB }], ramMiB },"
     " queue: { waiting: waitingSince === null ? 0 : 1, waitingSince, running, lastDoneAt: lastDone } });"
     f"const rows = {json.dumps(STAY, ensure_ascii=False)};",
     "rows.map((row) => [row.case, OnDemandSwap.freeAt(cellOf(row.resident), row.since, row, row.now)])",
     json.dumps([[row["case"], row["freeAt"]] for row in STAY], ensure_ascii=False),
     "#743, #744: первый миг, когда сборка может отдать карту, полоса считает так же, как контроллер: одна таблица `contract/on_demand_stay.json` "
     f"держит `rules::on_demand::Stay::free_at` и `OnDemandSwap.freeAt`, случаев {len(STAY)}. Разойдутся — краснеет тот, кто отошёл от таблицы"),

    ("swap_strip_never_counts_to_a_moment_before_the_rule_s", '',
     '''(() => { const at = (over) => swapSaid(swapGroup({ slice: 2, since: 885, ...over }))[1];
        return { pauseEndsLater: at({ holder: idle(998) }), sliceEndsLater: at({ holder: idle(990) }), answers: at({}), noPause: at({ waitSeconds: 0 }),
          longPause: at({ holder: idle(998), waitSeconds: 60 }) }; })()''',
     '''{"pauseEndsLater": "Swap on GPU 1 · not sooner than in 0:08", "sliceEndsLater": "Swap on GPU 1 · not sooner than in 0:05",
        "answers": "Swap on GPU 1 · not sooner than in 0:10", "noPause": "Swap on GPU 1 · not sooner than in 0:05",
        "longPause": "Swap on GPU 1 · not sooner than in 0:58"}''',
     "#744: до конца отрезка 5 с, но «не раньше чем» не обещает раньше правила. Ответ кончился 2 с назад — карта уйдёт не раньше чем через 8 с; "
     "qwen4 ещё отвечает — не раньше чем через 10 с, если ответ кончится сейчас; пауза кончилась раньше отрезка или поле 0 — 5 с, конец отрезка"),

    ("swap_strip_loading_by_the_last_start", '',
     '''(() => { const starting = (since, expectSeconds) => swapGroup({ waiting: { waits: { reason: "starting", card: 1, since, expectSeconds } },
          holders: [], lanes: [{ card: 1, state: "starting", holders: [], next: "c2", since }] });
        return { early: swapSaid(starting(993, 23.7)), late: swapSaid(starting(960, 23.7)), unmeasured: swapSaid(starting(993, null)),
          parts: [starting(993, 23.7), starting(993, null)].map((g) => OnDemandSwap.of(g, g.member("c2")).parts.length) }; })()''',
     '''{"early": ["load", "Loading on GPU 1 · 0:07 of ≈24 s", [["load", "loading ≈24 s", 29.5]]],
        "late": ["load", "Loading on GPU 1 · 0:40 of ≈24 s", [["load", "loading ≈24 s", 100]]],
        "unmeasured": ["load", "Loading on GPU 1 · 0:07, the last start was not measured", [["load", "loading: not measured", null]]],
        "parts": [1, 1]}''',
     "#743, решение координатора: загрузка идёт — у полосы одна часть, загрузка qwen3.8, ориентир — её прошлый старт (`expectSeconds`, "
     "`lastRun.healthSeconds` 23,7 с). Ответ не говорит, уходила ли перед стартом другая модель, поэтому отрезка и ответа нет. "
     "Без замера старта загрузка без заливки и сказана словами, а не нулём"),

    ("swap_strip_promises_no_swap_the_rule_does_not_make", '',
     '''(() => { const bare = { state: "measured", at: 700, healthSeconds: 23.7 };
        const two = (c1, c4, over) => swapSaid(swapGroup({ holders: [{ cellId: "c1", since: c1 }, { cellId: "c4", since: c4 }], ...over }));
        const several = two(892, 800), pauseDecides = two(885, 887, { slice: 2, other: idle(900) })[1], over = two(600, 700, { other: idle(995) })[1];
        const alike = [two(600, 700), two(700, 600), two(600, 600)].map((said) => said[1]);
        return { several, pauseDecides, over, alike,
          unmeasured: swapSaid(swapGroup({ holder: { lastRun: UNMEASURED } })), stale: swapSaid(swapGroup({ holder: { lastRun: { ...RUN, state: "stale" } } })),
          noFigures: swapSaid(swapGroup({ holder: { lastRun: bare } })), ramOnly: swapSaid(swapGroup({ holder: { lastRun: { ...bare, vramMiB: [], ramMiB: 4096 } } }))?.[0] ?? null,
          behind: swapSaid(swapGroup({ waiting: { waits: { reason: "behind", card: 1, first: "c4" } } })),
          free: swapSaid(swapGroup({ waiting: { waits: { reason: "free", card: 1, expectSeconds: 23.7 } } })),
          failed: swapSaid(swapGroup({ waiting: { mark: "failed", waits: { reason: "failed", error: "no room" } } })),
          markFailed: swapSaid(swapGroup({ waiting: { mark: "failed" } })),
          holderRow: swapSaid(swapGroup(), "c1"), noCard: swapSaid(swapGroup({ waiting: { waits: { reason: "no-room", card: null } } })),
          off: swapSaid(swapGroup({ on: false })), noClock: swapSaid(new OnDemandGroup(swapGroup().raw)),
          noSlice: swapSaid(swapGroup({ slice: null })), noSince: swapSaid(swapGroup({ since: null })),
          noWait: swapSaid(swapGroup({ waitSeconds: null })), noQueue: swapSaid(swapGroup({ holder: { queue: null } })),
          otherCard: swapSaid(swapGroup({ waiting: { waits: { reason: "no-room", card: 0 } } })) }; })()''',
     '''{"several": ["slice", "Swap on GPU 1 · not sooner than in 1:40",
                     [["slice", "gemma on the card 3:20 of 5:00", 66.7], ["answer", "gemma answers", null], ["load", "loading ≈24 s", null]]],
        "pauseDecides": "Swap on GPU 1 · not sooner than in 0:07", "over": "Swap on GPU 1 · after gemma answers and 10 s of quiet",
        "alike": ["Swap on GPU 1 · after qwen4 answers and 10 s of quiet", "Swap on GPU 1 · after gemma answers and 10 s of quiet",
                  "Swap on GPU 1 · after qwen4 answers and 10 s of quiet"],
        "unmeasured": null, "stale": null, "noFigures": null, "ramOnly": "slice", "behind": null, "free": null, "failed": null, "markFailed": null,
        "holderRow": null, "noCard": null, "off": null, "noClock": null, "noSlice": null, "noSince": null, "noWait": null, "noQueue": null, "otherCard": null}''',
     "#743: полоса не обещает перестановку, которой правило не сделает. Сборку на карте без замера памяти (не measured, или measured без "
     "цифр VRAM и RAM) правило не сдвигает — полосы нет, остаётся строка причины; замер одной RAM правилу хватает. "
     "Несколько сборок на карте — полоса называет ту, которую правило отпустит раньше (gemma), и «не раньше» верно для всех: решает не один "
     "отрезок, но и пауза (#744); поровну — ту, что пришла на карту раньше, и имя не скачет. negative: "
     "уступает очередь, место есть, старт не удался, строка самой qwen4, нет карты, группа выключена, нет часов, нет поля отрезка или паузы, "
     "нет прихода на карту, прокси молчит об ответах qwen4, на названной карте никого — полосы нет"),

    ("swap_strip_names_the_card_that_frees_first", '',
     '''(() => { const head = (over) => swapSaid(twoCards(over))?.[1] ?? null;
        return { gpu1First: swapSaid(twoCards()), gpu0First: head({ c1: 730, c4: 990 }), onlyGpu0TakesIt: head({ fit: { takes: [0] } }), noCardFit: head({ fit: null }),
          gpu0Stands: head({ c1: 100, holder: idle(300) }), bothStand: head({ c1: 100, c4: 100, holder: idle(300), other: idle(300) }) }; })()''',
     '''{"gpu1First": ["slice", "Swap on GPU 1 · not sooner than in 0:30",
                       [["slice", "gemma on the card 4:30 of 5:00", 90], ["answer", "gemma answers", null], ["load", "loading ≈24 s", null]]],
        "gpu0First": "Swap on GPU 0 · not sooner than in 0:30", "onlyGpu0TakesIt": "Swap on GPU 0 · not sooner than in 4:50",
        "noCardFit": "Swap on GPU 0 · not sooner than in 4:50", "gpu0Stands": "Swap on GPU 1 · not sooner than in 0:30", "bothStand": null}''',
     "#743, ревью !1221 (F1): группа на двух картах. Причина ожидания называет первую занятую карту, GPU 0, а правило обходит все карты, которые "
     "берут ждущую сборку (`cardFit.takes`). На GPU 0 отрезок кончится через 4:50, на GPU 1 через 0:30 — полоса называет GPU 1, 0:30 и модель на "
     "ней. negative: сборку берёт одна GPU 0, или контроллер старый и `cardFit` не говорит, — GPU 0, 4:50; GPU 0 стоит без перестановки давно — "
     "GPU 1; стоят обе — полосы нет"),

    ("swap_strip_leaves_a_card_the_rule_keeps", '',
     '''(() => { // qwen4 came at 600, its slice is over at 900: its last answer decides when the rule may move it.
        const said = (g) => [swapSaid(g)?.[1] ?? null, g.whyWords(g.member("c2"))];
        const quiet = (lastDoneAt) => said(swapGroup({ since: 600, holder: idle(lastDoneAt) }));
        const hour = said(new OnDemandGroup(swapGroup({ since: 600, holder: idle(990) }).raw, 990 + 3600));
        const both = { holders: [{ cellId: "c1", since: 100 }, { cellId: "c4", since: 100 }], holder: idle(300) };
        return { s7: quiet(983), s15: quiet(975), s16: quiet(974), hour, neighbourAnswers: said(swapGroup(both)), neighbourInSlice: said(swapGroup({ ...both, holders: [both.holders[0], { cellId: "c4", since: 900 }] })),
          draining: swapSaid(swapGroup({ since: 600, holder: idle(300), waiting: { waits: { reason: "draining", card: 1, holder: "c1", since: 995 } } }))[1] }; })()''',
     '''{"s7": ["Swap on GPU 1 · after qwen4 answers and 10 s of quiet", "waits: no room left on GPU 1"],
        "s15": ["Swap on GPU 1 · after qwen4 answers and 10 s of quiet", "waits: no room left on GPU 1"],
        "s16": [null, "waits: no room left on GPU 1"], "hour": [null, "waits: no room left on GPU 1"],
        "neighbourAnswers": [null, "waits: no room left on GPU 1"], "neighbourInSlice": [null, "waits: no room left on GPU 1"],
        "draining": "Swap on GPU 1 · after qwen4 answers"}''',
     "#743, ревью !1221 (F2): срок qwen4 прошёл, а контроллер всё говорит «нет места» — её памяти ждущей модели мало, и перестановки не будет. "
     "Через 15 с (3 чтения групп) полоса уходит, стоит строка «ждёт: на GPU 1 не осталось места»; 7 и 15 с назад — полоса ещё стоит. "
     "Соседка по карте ничего не меняет: правило взвешивает ту, что молчит дольше всех, и пока она стоит, соседку не трогает — отвечает ли gemma "
     "или идёт её отрезок. negative: контроллер уже решил перестановку (`draining`) — полоса есть"),

    ("swap_strip_passes_over_a_card_the_rule_gives_another", '',
     '''(() => { const head = (over) => swapSaid(twoCards(over))?.[1] ?? null;
        const mistral = (waits) => [cell("c5", "mistral", { lastRun: RUN, queue: { waiting: 1, waitingSince: 950, running: 0, lastDoneAt: null }, waits, cardFit: { takes: [1] } })];
        const swap = (state) => ({ lane1: { state, next: "c5", since: 995 }, more: mistral({ reason: state, card: 1, holder: "c4", since: 995 }) });
        return { firstForIt: head({ more: mistral({ reason: "no-room", card: 1 }) }), givenToIt: head(swap("draining")),
          outsider: head({ heldBy: [{ cellId: "cX", name: "outsider", cards: [1] }] }), outsiderElsewhere: head({ heldBy: [{ cellId: "cX", name: "outsider", cards: [2] }] }),
          behindThis: head({ more: mistral({ reason: "behind", card: 1, first: "c2" }) }), besideAlready: head(swap("starting")) }; })()''',
     '''{"firstForIt": "Swap on GPU 0 · not sooner than in 4:50", "givenToIt": "Swap on GPU 0 · not sooner than in 4:50",
        "outsider": "Swap on GPU 0 · not sooner than in 4:50", "outsiderElsewhere": "Swap on GPU 1 · not sooner than in 0:30",
        "behindThis": "Swap on GPU 1 · not sooner than in 0:30", "besideAlready": "Swap on GPU 1 · not sooner than in 0:30"}''',
     "#743, ревью !1221: GPU 1 освободится раньше, но не для этой сборки — полоса её не называет. Дольше всех GPU 1 ждёт mistral (её причина — "
     "«нет места» на GPU 1), GPU 1 уже отдают ей, или GPU 1 держит сборка вне группы. negative: mistral стоит в очереди за этой сборкой или уже "
     "грузится рядом с gemma, чужая сборка держит другую карту — следующая на GPU 1 эта сборка"),

    ("swap_strip_says_the_number_of_its_card", '',
     '''[0, 3].map((card) => { const head = (waits, since = 892) =>
          swapSaid(swapGroup({ cards: [card], lanes: [laneOf(card, "c1", since)], waiting: { waits: { card, ...waits } } }))[1];
        return [head({ reason: "no-room" }), head({ reason: "no-room" }, 600), head({ reason: "draining", holder: "c1", since: 995 }),
          head({ reason: "starting", since: 993, expectSeconds: 23.7 }), head({ reason: "starting", since: 993, expectSeconds: null })]; })''',
     '''[["Swap on GPU 0 · not sooner than in 3:12", "Swap on GPU 0 · after qwen4 answers and 10 s of quiet", "Swap on GPU 0 · after qwen4 answers",
         "Loading on GPU 0 · 0:07 of ≈24 s", "Loading on GPU 0 · 0:07, the last start was not measured"],
        ["Swap on GPU 3 · not sooner than in 3:12", "Swap on GPU 3 · after qwen4 answers and 10 s of quiet", "Swap on GPU 3 · after qwen4 answers",
         "Loading on GPU 3 · 0:07 of ≈24 s", "Loading on GPU 3 · 0:07, the last start was not measured"]]''',
     "#743, ревью !1221 (M3): в словах полосы стоит номер карты из ответа контроллера — GPU 0 и GPU 3, в каждом из пяти её видов"),

    ("swap_strip_says_a_name_as_text", '',
     r"""(() => { const holder = { name: '<img src=x onerror="alert(1)">' }, draining = { reason: "draining", card: 1, holder: "c1", since: 995 };
        return [swapGroup({ holder }), swapGroup({ since: 600, holder }), swapGroup({ holder, waiting: { waits: draining } })]
          .map((g) => OnDemandSwap.of(g, g.member("c2")).html())
          .map((html) => [html.includes("<img"), html.split("&lt;img src=x onerror=&quot;alert(1)&quot;&gt;").length - 1]); })()""",
     '[[false, 6], [false, 6], [false, 6]]',
     "#743, ревью !1221 (M3): имя модели пишет человек, полоса говорит его текстом. Разметка в имени не попадает в страницу ни из заголовка (слова, "
     "подсказка, имя для экранного чтеца), ни из частей. Имя целиком стоит в каждом из 6 мест, где полоса его называет"),

    ("swap_strip_words_in_russian", '',
     '''await (async () => { await I.setLang("ru");
        try { return [swapGroup({ slice: 2, since: 892 }), swapGroup({ since: 600 }),
          swapGroup({ waiting: { waits: { reason: "starting", card: 1, since: 993, expectSeconds: 23.7 } }, holders: [] })]
          .map((g) => swapSaid(g)); } finally { await I.setLang("en"); } })()''',
     '''[["slice", "Перестановка на GPU 1 · не раньше чем через 0:12",
         [["slice", "qwen4 на карте 1:48 из 2:00", 90], ["answer", "ответ qwen4", null], ["load", "загрузка ≈24 с", null]]],
        ["answer", "Перестановка на GPU 1 · после ответа qwen4 и 10 с тишины",
         [["slice", "отрезок 5:00 прошёл", 100], ["answer", "ответ qwen4", null], ["load", "загрузка ≈24 с", null]]],
        ["load", "Загрузка на GPU 1 · 0:07 из ≈24 с", [["load", "загрузка ≈24 с", 29.5]]]]''',
     "#743, #744: слова полосы по-русски — как в решениях владельца 22.12.2026: «не раньше чем через M:SS», «после ответа qwen4 и 10 с "
     "тишины», без отсчёта"),

    ("swap_strip_cut_words_are_whole_in_the_hover", '',
     r"""(() => { // Each line the style may cut, as drawn: its hover and the words it shows.
        const lines = (g) => [...OnDemandSwap.of(g, g.member("c2")).html().matchAll(/<(?:div class="pb-swap-head"|span class="pb-swap-part )([^>]*)>(.*?)<\/(?:div|span)>/g)]
          .map(([, attrs, inner]) => [/ title="([^"]*)"/.exec(attrs)?.[1] ?? null, strip(inner)]);
        const drawn = [swapGroup({ since: 892 }), swapGroup({ since: 600 }),
          swapGroup({ waiting: { waits: { reason: "starting", card: 1, since: 993, expectSeconds: 23.7 } }, holders: [] })].map(lines);
        return [drawn.map((rows) => rows.length), drawn.flat().filter(([hover, words]) => hover !== words), drawn[1][0]]; })()""",
     '[[4, 4, 2], [], ["Swap on GPU 1 · after qwen4 answers and 10 s of quiet", "Swap on GPU 1 · after qwen4 answers and 10 s of quiet"]]',
     "#743, #744: в узкой панели длинное имя модели съедает конец строки, а там пауза «и 10 с тишины». Строка полосы и каждая её часть "
     "говорят свои слова целиком во всплывающей подсказке, в каждом виде полосы"),

    ("group_reading", '',
     '''(() => { const g = new OnDemandGroup(group(), NOW);
        const broken = new OnDemandGroup({ id: "g9", unreadable: "the record is not JSON" }, NOW);
        const noClock = new OnDemandGroup(group());
        return { group: [g.id, g.hostId, g.cards, g.sliceMinutes, g.waitSeconds],
          outsider: g.name("cX"), broken: [broken.unreadable, broken.cells.length],
          waited: [g.waited(g.member("c2")), g.waited(g.member("c1")), noClock.waited(noClock.member("c2"))], queue: g.queue(g.member("c1")),
          start: [OnDemandGroup.start(g.member("c1")), OnDemandGroup.start(g.member("c2")), OnDemandGroup.start(g.member("c3")),
                  OnDemandGroup.start(cell("c9", "x", { lastRun: { state: "measured", healthSeconds: 0 } }))] }; })()''',
     '''{"group": ["g1a2b3c4d", "hotel", [1], 5, 10],
        "outsider": "an assembly outside the group", "broken": ["the record is not JSON", 0], "waited": ["2:10", "", ""], "queue": null,
        "start": [{"seconds": 29.5, "stale": false}, null, {"seconds": 42.6, "stale": true}, null]}''',
     "Время ожидания читается из очереди прокси. Без часов страницы его не вычисляют. Время запуска берут из замера."),

    ("lanes_per_card", '',
     '''(() => { const lanes = [{ card: 0, state: "steady", holders: [] },
                                { card: 1, state: "draining", holders: [{ cellId: "c1", since: 800 }, { cellId: "c4", since: 900 }], next: "c3" }];
        const g = new OnDemandGroup(group({ cards: [0, 1], switch: { lanes } }), NOW);
        const old = new OnDemandGroup(group({ switch: { state: "steady", holder: "c1", holderSince: 800 } }), NOW);
        const empty = new OnDemandGroup(group({ switch: { ...old.switch, holders: [] } }), NOW);
        return { lanes: g.lanes.map((lane) => [lane.card, lane.state, lane.holders.map((holder) => [holder.cellId, holder.since])]),
          laneOf: ["c1", "c4", "c3", "c2"].map((id) => g.laneOf(id)?.card),
          oldAnswer: [old.laneOf("c1")?.card, old.lanes[0].holders ?? null], empty: empty.laneOf("c1") }; })()''',
     '''{"lanes": [[0, "steady", []], [1, "draining", [["c1", 800], ["c4", 900]]]],
        "laneOf": [1, 1, 1, null], "oldAnswer": [1, [{"cellId": "c1", "since": 800}]], "empty": null}''',
     "Группа связывает с картой обе сборки и ту, которая встаёт. Старый ответ читается по первой карте. Пустой список имеет приоритет над старым полем."),

    ("host_key_and_output_join", '',
     '''(() => { const groups = reading([group(), group({ id: "g2", hostId: "skynet", cards: [0] })]);
        return { hotel: groups.forHost("hotel").map((g) => g.id), legacy: groups.forHost("skynet").map((g) => g.id),
          controller: groups.forHost("controller").map((g) => g.id), other: groups.forHost("india").length,
          byOutput: [groups.byOutput("out:mm:c2").cell.cellId, groups.byOutput("mm:c2").cell.cellId, groups.byOutput(""), groups.byOutput("out:mm:cX")],
          reason: groups.reason("out:mm:c2"), reasonUnknown: groups.reason("out:mm:cX"), reasonNoWait: groups.reason("out:mm:c1"),
          noAnswer: new OnDemand().reason("out:mm:c2") }; })()''',
     '''{"hotel": ["g1a2b3c4d"], "legacy": ["g2"], "controller": ["g2"], "other": 0,
        "byOutput": ["c2", "c2", null, null], "reason": "waits: no room left on GPU 1",
        "reasonUnknown": "", "reasonNoWait": "", "noAnswer": ""}''',
     "старый id контроллера и controller — одна машина; очередь «Маршрутизации» соединяется с группой тем же id выхода, которым ключит модель она; модели"
     " вне группы и сборке, которой нечего ждать, причины не говорят"),

    ("card_of_saved_assembly", '',
     '''(() => {
        const g=(card,may=true,takes=[card])=>group({id:"g"+card,cards:[card],on:!card,cells:[],admits:[{cellId:"c1",may,cardFit:{takes}}]});
        const read=(rows,server)=>OnDemandCellRow.read({groups:groupsOf(rows),cellId:"c1",server,admin:true})?.group.id || null;
        const pinned={slotConfig:{ENV:"CUDA_VISIBLE_DEVICES=1"}};
        return [read([g(0),g(1)],pinned), read([g(1),g(0)],pinned),read([g(0),g(1)],{gpuMem:{0:0,1:512}}),
          read([g(0)],pinned),read([g(1,false)],pinned),read([g(1,true,[])],pinned),read([group({cells:[]})],pinned),
          read([g(0),g(1)],{}),read([g(0),g(1)],{gpuMem:{0:4,1:512}}),read([g(1),group({cards:[0]})],pinned)];
     })()''', '''["g1","g1","g1",null,null,null,null,null,null,"g1a2b3c4d"]''',
     "Saved assembly: use the whole placement and admission, including a group switched off. Never move a member."),

    ("cell_row_reading", '',
     '''(() => { const R = (shown, id, admin = true, more = {}) => { const one = OnDemandCellRow.read({ groups: groupsOf(shown), cellId: id, admin, ...more });
          return one && [one.group.id, one.state, one.join, one.leave]; };
        const inside = [group()]; const outside = [group({ admits:[{cellId:"c1",may:true,cardFit:{takes:[1]}}], cells: group().cells.filter((c) => c.cellId !== "c1") })];
        return { member: R(inside, "c1"), memberViewer: R(inside, "c1", false),
          out: R(outside, "c1"), outStoppedAsBefore: R(outside, "c1", true, { running: false }), outViewer: R(outside, "c1", false), noGroup: R([], "c1"),
          broken: R([{ id: "gX", hostId: "hotel", unreadable: "does not read" }], "c1"),
          gone: R([group({ cells: [cell("c9", "Old", { gone: "no such assembly" })] })], "c9"), noId: R(inside, "") }; })()''',
     '''{"member": ["g1a2b3c4d", "in", "none", "open"], "memberViewer": ["g1a2b3c4d", "in", "none", "none"],
        "out": ["g1a2b3c4d", "out", "open", "none"], "outStoppedAsBefore": ["g1a2b3c4d", "out", "open", "none"], "outViewer": ["g1a2b3c4d", "out", "none", "none"],
        "noGroup": null, "broken": null, "gone": null, "noId": null}''',
     "строка группы на странице сборки (#335): сборка в группе — «убрать», её нет в группе — «в группу», работающей и остановленной одинаково (#456:"
     " правило «только работающая» снято по макету #453, экран 2; negative: прежний вызов с running: false кнопку не закрывает); зрителю кнопки нет ни в"
     " одном случае; а там, где сказать нечего, строки нет вовсе — машина без группы, группа, которая не читается, сборка, которой нет во флоте (gone), и"
     " пустое имя: «не в группе» там было бы словом, которого никто не говорил"),

    ("cell_row_words", '',
     '''(() => { const outside = [group({ admits:[{cellId:"c1",may:true,cardFit:{takes:[1]}}], cells: group().cells.filter((c) => c.cellId !== "c1") })];
        const draw = (shown, id, admin = true, refused = "") => { const reading = OnDemandCellRow.read({ groups: groupsOf(shown), cellId: id, admin });
          const html = OnDemandCellRow.html(reading, { cellId: id, cards: "GPU 1 · RTX 5090", refused }); const root = el("div"); root.innerHTML = html;
          const one = (sel) => root.querySelector(sel); const note = one('[data-t="on-demand-cell-note"]');
          return { words: strip(html), state: one('[data-t="on-demand-cell"]')?.getAttribute("data-t-state") || null,
            join: one("[data-od-join]") ? [one("[data-od-join]").getAttribute("data-od-join"), one("[data-od-join]").getAttribute("data-od-group"),
              one("[data-od-join]").getAttribute("disabled") !== null] : null,
            leave: one("[data-od-leave]") ? [one("[data-od-leave]").getAttribute("data-od-leave"), one("[data-od-leave]").getAttribute("data-od-group")] : null,
            note: note ? [textOf(note), note.getAttribute("role")] : null }; };
        return { member: draw([group()], "c1"), out: draw(outside, "c1"), viewer: draw(outside, "c1", false),
          viewerMember: draw([group()], "c1", false), refused: draw(outside, "c1", true, "c1 runs on GPU 0, the group holds GPU 1"),
          none: OnDemandCellRow.html(null, { cellId: "c1" }) }; })()''',
     '''{"member": {"words": "On-demand group · GPU 1 · RTX 5090 · this assembly is in the group Out of the group", "state": "in", "join": null, "leave": ["c1", "g1a2b3c4d"], "note": null},
        "out": {"words": "On-demand group · GPU 1 · RTX 5090 · this assembly is not in the group Into the group", "state": "out", "join": ["c1", "g1a2b3c4d", false], "leave": null, "note": null},
        "viewer": {"words": "On-demand group · GPU 1 · RTX 5090 · this assembly is not in the group", "state": "out", "join": null, "leave": null, "note": null},
        "viewerMember": {"words": "On-demand group · GPU 1 · RTX 5090 · this assembly is in the group", "state": "in", "join": null, "leave": null, "note": null},
        "refused": {"words": "On-demand group · GPU 1 · RTX 5090 · this assembly is not in the group Into the group c1 runs on GPU 0, the group holds GPU 1", "state": "out", "join": ["c1", "g1a2b3c4d", false], "leave": null, "note": ["c1 runs on GPU 0, the group holds GPU 1", "alert"]},
        "none": ""}''',
     "строка называет группу и её карты, говорит «в группе» или «нет в группе» и несёт одну кнопку с id сборки и группы — открытую, работает сборка или"
     " стоит (#456), без слов под ней; отказ контроллера стоит под строкой так, как пришёл, с role=alert, и кнопка остаётся открытой — можно нажать ещё раз;"
     " зрителю строка читается без кнопки; а где строки нет, ничего и не нарисовано"),

    ("refusal_read", '',
     '''(() => { const R = (record, id = "c1") => OnDemandRefusal.read(nodeWith(record === undefined ? {} : { c1: record }), id);
        return { keyed: R(HELD), plainKey: R({ error: "no room on the card", key: "onDemandNope", at: 1 }), plain: R({ error: "no room", at: 1 }),
          nullField: R(null), absent: R(undefined), emptyRecord: R({}), keyOfNoWords: R({ key: "onDemandNope", at: 1 }), blank: R({ error: "  ", at: 1 }),
          asString: R("refused"), asNumber: R(7), asList: R([HELD]), otherCell: R(HELD, "c2"), unknownCell: R(HELD, "c9"), noId: R(HELD, ""),
          noNode: OnDemandRefusal.read(null, "c1"), noServers: OnDemandRefusal.read({ id: "hotel" }, "c1") }; })()''',
     '''{"keyed": {"words": "c1 would start on GPU 1, which the on-demand group g1a2b3c4d holds while it is on: run it on another card, or switch the group off first.", "key": "onDemandStartHeld"},
        "plainKey": {"words": "no room on the card", "key": ""}, "plain": {"words": "no room", "key": ""},
        "nullField": null, "absent": null, "emptyRecord": null, "keyOfNoWords": null, "blank": null,
        "asString": null, "asNumber": null, "asList": null, "otherCell": null, "unknownCell": null, "noId": null, "noNode": null, "noServers": null}''',
     "последний отказ старта (#360) читается с серверной строки машины: ключ, который есть у страницы, — словами страницы с картой из params, а ключ, которого"
     " нет, — английской фразой контроллера как она пришла; null — отказа нет; нет поля вовсе (контроллер до #346) — тоже ничего и не ошибка; запись без слов, пустая"
     " строка и не-запись (строка, число, список) — ничего: слов, которых контроллер не говорил, страница не выдумывает; чужая сборка и неизвестная — тоже ничего"),

    ("refusal_cell_row", '',
     '''await (async () => { const outside = group({ admits:[{cellId:"c1",may:true,cardFit:{takes:[1]}}], cells: group().cells.filter((c) => c.cellId !== "c1") });
        const stand = (record, { shown = [outside], viewer = false } = {}) => { const s = page({ viewer, node: nodeWith(record === undefined ? {} : { c1: record, c2: record }) });
          st.ui.latestOnDemand = { answer: answer(shown), at: nowMs }; return s; };
        const draw = (s, id = "c1") => { const root = el("div"); root.innerHTML = s.view.rowHtml(id);
          const note = root.querySelector('[data-t="on-demand-cell-refusal"]');
          return { text: textOf(root), refusal: note ? [textOf(note), note.getAttribute("data-t-state"), note.getAttribute("role"), note.getAttribute("class")] : null }; };
        const keyed = draw(stand(HELD)); const nulled = draw(stand(null)); const absent = draw(stand(undefined));
        const pressed = stand(HELD); pressed.view.rowWords.set("c1", "The assembly did not join the group: no"); const both = draw(pressed);
        const next = stand(HELD); const first = draw(next).refusal !== null; next.view.node = () => nodeWith({ c1: null }); const second = draw(next).refusal;
        return { keyed: keyed.refusal, nulled: nulled.refusal, absent: absent.refusal, sameWords: [nulled.text === absent.text, nulled.text.includes("Into the group")],
          plain: draw(stand({ error: "no room", at: 1 })).refusal, viewer: draw(stand(HELD, { viewer: true })).refusal,
          enable: [false,true].map(viewer => draw(stand(GROUP_OFF, { shown: [group({on:false})], viewer }), "c2").text.includes("Enable group")),
          member: draw(stand(GROUP_OFF, { shown: [group()] }), "c2").refusal, runs: draw(stand(HELD), "c1").refusal !== null,
          old: draw(stand({ ...HELD, at: 1 })).refusal !== null, fresh: draw(stand({ ...HELD, at: NOW })).refusal !== null,
          both: [both.text.includes("did not join the group: no"), both.refusal !== null], gone: [first, second],
          noGroup: stand(HELD, { shown: [] }).view.rowHtml("c1") }; })()''',
     '''{"keyed": ["c1 would start on GPU 1, which the on-demand group g1a2b3c4d holds while it is on: run it on another card, or switch the group off first.", "onDemandStartHeld", null, "launch-cell-group-note is-refused"],
        "nulled": null, "absent": null, "sameWords": [true, true],
        "plain": ["no room", "plain", null, "launch-cell-group-note is-refused"],
        "viewer": ["c1 would start on GPU 1, which the on-demand group g1a2b3c4d holds while it is on: run it on another card, or switch the group off first.", "onDemandStartHeld", null, "launch-cell-group-note is-refused"],
        "enable": [true,false], "member": ["c2 is in the on-demand group g1a2b3c4d, which is off: switch the group on, and it puts its assemblies on its cards itself.", "onDemandStartGroupOff", null, "launch-cell-group-note is-refused"],
        "runs": true, "old": true, "fresh": true, "both": [true, true], "gone": [true, null], "noGroup": ""}''',
     "строка сборки (#360): последний отказ старта стоит абзацем под строкой группы — словами страницы с картой и тем, что нужно сделать, а без ключа английской"
     " фразой контроллера; зрителю он виден так же; у сборки в группе — тоже; role=alert нет: это состояние, которое держит контроллер, а не событие. Страница"
     " ничего не снимает сама: отказ стоит и у сборки, которая уже работает, и при `at` в прошлом, и при свежем — пока в следующем ответе нет записи; null и нет поля — строка"
     " такая же, как без отказа, без пустого абзаца; отказ нажатия «В группу» и отказ старта стоят вместе; где группы нет, строки нет, и отказа тоже"),

    ("refusal_frozen_answers", '',
     '''(() => {
        const rows = []; const walk = (x) => { if (Array.isArray(x)) x.forEach(walk); else if (x && typeof x === "object") { if ("startRefusal" in x && "cellId" in x) rows.push(x); Object.values(x).forEach(walk); } };
        frozen.forEach(walk);
        const asNode = (row) => ({ ...NODE, servers: [row] });
        const drawn = (row) => {
          const s = page({ node: asNode(row) });
          const shown = group({ cells: [cell(row.cellId, "Hotel", { mark: "open" })] });
          st.ui.latestOnDemand = { answer: answer([shown]), at: nowMs };
          const root = el("div");
          root.innerHTML = s.view.rowHtml(row.cellId);
          return [root.querySelectorAll('[data-t="on-demand-cell-refusal"]').map(textOf), !!root.querySelector('[data-t="on-demand-cell"]')];
        };
        const kept = { ...rows[0], startRefusal: HELD };
        const { startRefusal, ...old } = rows[0];
        return { enough: rows.length >= 61, allNull: rows.every((row) => row.startRefusal === null),
          readNone: rows.every((row) => OnDemandRefusal.read(asNode(row), row.cellId) === null),
          frozen: rows.map(drawn).every(([lines, row]) => lines.length === 0 && row), kept: drawn(kept), noField: drawn(old) }; })()''',
     '''{"enough": true, "allNull": true, "readNone": true, "frozen": true,
        "kept": [["c1 would start on GPU 1, which the on-demand group g1a2b3c4d holds while it is on: run it on another card, or switch the group off first."], true],
        "noField": [[], true]}''',
     "Страница сборки выводит последний отказ из ответа контроллера. Замороженный ответ с null и старый ответ без поля не рисуют отказ."),

    ("cell_row_join_press", '',
     '''await (async () => { const outside = group({ admits:[{cellId:"c1",may:true,cardFit:{takes:[1]}}], cells: group().cells.filter((c) => c.cellId !== "c1") });
        const stand = (over = {}) => { const s = page(over); st.ui.latestOnDemand = { answer: answer([outside]), at: nowMs }; return s; };
        const rowOf = (s) => { const root = el("div"); root.innerHTML = s.view.rowHtml("c1"); return root; };
        const press = async (s, root) => { s.view.doc.fire("click", { target: hit(root, "[data-od-join]") }); await settle(); await settle(); };
        const ok = stand(); await press(ok, rowOf(ok));
        const refused = stand({ refuse: "c1 runs on GPU 0, the group holds GPU 1" }); await press(refused, rowOf(refused));
        const afterWrites = refused.log.writes.length; const after = textOf(rowOf(refused)); const kept = [refused.view.rowWords.get("c1")];
        refused.log.refuse = null; await press(refused, rowOf(refused));
        const busy = stand(); let letGo; busy.log.gate = new Promise((done) => { letGo = done; });
        const root = rowOf(busy); busy.view.doc.fire("click", { target: hit(root, "[data-od-join]") }); busy.view.doc.fire("click", { target: hit(root, "[data-od-join]") });
        const during = busy.log.writes.length; letGo(); await settle(); await settle();
        const viewer = stand({ viewer: true }); viewer.view.doc.fire("click", { target: el("button", { "data-od-join": "c1", "data-od-group": "g1a2b3c4d" }) }); await settle();
        const nothing = stand({ noNode: true });
        return { ok: [ok.log.writes, ok.log.asks.length, ok.log.refreshed, ok.log.redrawn], refused: [afterWrites, after.includes("c1 runs on GPU 0"), kept],
          again: [refused.log.writes.length, refused.view.rowWords.size, refused.log.refreshed], busy: [during, busy.log.writes.length], viewer: viewer.log.writes,
          noNode: nothing.view.rowHtml("c1"), unread: (() => { const s = stand(); st.ui.latestOnDemand = undefined; return s.view.rowHtml("c1"); })() }; })()''',
     '''{"ok": [[["/api/on-demand/group/add", {"groupId": "g1a2b3c4d", "cellId": "c1"}]], 0, 1, 1],
        "refused": [1, true, ["The assembly did not join the group: c1 runs on GPU 0, the group holds GPU 1"]],
        "again": [2, 0, 2], "busy": [1, 1], "viewer": [], "noNode": "", "unread": ""}''',
     "«В группу» пишет add с id группы и сборки, без вопроса, берёт чтение заново и просит перерисовать страницу; отказ контроллера стоит в строке его словами"
     " под «Сборка не вошла в группу», пока не нажмёшь ещё раз, а удачное нажатие слова снимает; второе нажатие, пока первое на проводе, не пишется;"
     " зритель написать не может, даже если нажал на чужую кнопку; без узла машины и без чтения групп строка пуста"),

    ("cell_row_leave_press", '',
     '''await (async () => { const stand = (over = {}, shown = group()) => { const s = page(over); st.ui.latestOnDemand = { answer: answer([shown]), at: nowMs }; return s; };
        const run = async (s, id = "c1") => { const root = el("div"); root.innerHTML = s.view.rowHtml(id);
          s.view.doc.fire("click", { target: hit(root, "[data-od-leave]") }); await settle(); await settle(); return textOf((() => { const r = el("div"); r.innerHTML = s.view.rowHtml(id); return r; })()); };
        const ok = stand(); const okRow = await run(ok);
        const kept = stand({ refuseAsk: true }); await run(kept);
        const failed = stand({ stopped: { ok: false, error: "no scout has reported for host hotel" } }); const failedRow = await run(failed);
        const stopped = stand(); await run(stopped, "c2");
        const refused = stand({ refuse: "no on-demand group g1a2b3c4d" }); const refusedRow = await run(refused);
        return { ok: [ok.log.writes, ok.log.asks, ok.log.refreshed, ok.log.redrawn, okRow.includes("Taken out")], kept: [kept.log.writes, kept.log.asks.length],
          failed: [failed.log.writes.length, failedRow.endsWith("Taken out of the group, and did not stop: no scout has reported for host hotel")],
          stoppedOne: stopped.log.writes, refused: refusedRow.endsWith("The assembly did not leave the group: no on-demand group g1a2b3c4d") }; })()''',
     '''{"ok": [[["/api/on-demand/group/remove", {"groupId": "g1a2b3c4d", "cellId": "c1"}]], ["Take the assembly out of the group? It stops."], 1, 1, false],
        "kept": [[], 1], "failed": [1, true], "stoppedOne": [["/api/on-demand/group/remove", {"groupId": "g1a2b3c4d", "cellId": "c2"}]],
        "refused": true}''',
     "«Убрать из группы» сначала спрашивает — сборка остановится (#333) — и без согласия не пишет ничего; с согласием пишет remove, берёт чтение заново"
     " и просит перерисовку; если контроллер сказал, что остановить не вышло, строка говорит это словами — иначе сборка стояла бы на картах вне группы"
     " с виду нормально; остановленной сборке группы кнопка тоже работает; отказ контроллера стоит в строке словами"),

    ("gone_assembly_leaves_from_the_list", '',
     '''await (async () => {
        const withGone = group({ cells: [...group().cells, cell("c9", "Old", { gone: "no such assembly" })] });
        st.ui.latestOnDemand = { answer: answer([withGone]), at: nowMs };
        const render = (stand) => {
          const root = el("div");
          root.innerHTML = new RackLegend({ rows: stand.view.list(NODE).items() }).html();
          return root;
        };
        const press = async (stand) => {
          stand.doc.fire("click", { target: hit(render(stand), '[data-t="on-demand-list-leave"]') });
          await settle();
        };
        const admin = page({ stopped: { sent: false, why: "gone" } });
        const viewer = page({ viewer: true });
        const refused = page({ refuse: "no on-demand group g1a2b3c4d" });
        const goneRow = hit(render(admin), '[data-t-id="c9"]');
        const canLeave = render(admin).querySelectorAll("[data-od-leave]").map((el) => el.dataset.odLeave);
        await press(admin);
        await press(refused);
        const warning = hit(render(refused), '[data-t="on-demand-list-refused"]');
        refused.log.refuse = null;
        await press(refused);
        return { canLeave, viewer: render(viewer).querySelectorAll("[data-od-leave]").length,
          gone: goneRow.getAttribute("data-t-state"), writes: admin.log.writes, asks: admin.log.asks,
          refreshed: admin.log.refreshed, row: admin.view.rowHtml("c9"), rowWords: admin.view.rowWords.size,
          refusal: [warning.getAttribute("role"), textOf(warning)],
          cleared: !render(refused).querySelector('[data-t="on-demand-list-refused"]') }; })()''',
     '''{"canLeave": ["c9"], "viewer": 0, "gone": "gone", "writes": [["/api/on-demand/group/remove", {"groupId": "g1a2b3c4d", "cellId": "c9"}]],
        "asks": ["Take c9 out of the group? This assembly is no longer on the machine."], "refreshed": 1, "row": "", "rowWords": 0,
        "refusal": ["alert", "The assembly did not leave the group: no on-demand group g1a2b3c4d"], "cleared": true}''',
     "Администратор удаляет запись исчезнувшей сборки в списке групп. Отказ появляется в списке и исчезает после успешного повтора."),

    ("group_list_hangs_on_the_beat", '',
     '''(() => { const { view } = page(); let calls = 0;
        view.paintList = () => { calls += 1; };
        for (const tick of BEAT) tick();
        return [BEAT.size, calls]; })()''',
     '[1,1]', "Такт монитора обновляет время в строках списка групп."),

    ("machine_controls_from_recorded_answers", '',
     '''await (async () => {
        const off = recorded("on_demand · POST /api/on-demand/group/create").group;
        const on = recorded("on_demand · GET /api/on-demand/groups?hostId=foxtrot");
        const node = { ...NODE, id: off.hostId, name: "Foxtrot", online: true, servers: [],
          gpus: NODE.gpus.map((gpu) => ({ ...gpu, memoryTotalMiB: 24576, memoryFreeMiB: 24576 })) };
        st.setState(recorded("machine · GET /api/state"));
        st.setTopology({ ...recorded("machine · GET /api/topology"), nodes: [node] });
        st.ui.accountRole = "admin";
        const render = () => {
          const root = el("div");
          const side = machineSideHtml(node, []);
          root.innerHTML = machineHeadOf(node, { side }).html();
          return root;
        };
        const lane = (root, index) => root.querySelectorAll('[data-t="machine-map-lane"]').find((el) => el.dataset.tId === "gpu-" + index);
        const visible = (root) => {
          const cards = [lane(root, 0), lane(root, 1)];
          const caption = (card) => card.children.find((el) => el.getAttribute("class")?.startsWith("ui-lane-head"));
          const sw = hit(root, '[data-t="on-demand-list-switch"]');
          const side = hit(root, '[data-t="machine-side"]');
          return { checks: cards.map((card) => card.querySelectorAll('[role="checkbox"]').length),
            series: cards.map((card) => caption(card).getAttribute("class")),
            badges: cards.map((card) => card.querySelectorAll("span").filter((el) => el.getAttribute("class") === "ui-badge").map(textOf)),
            switch: sw.getAttribute("aria-checked"), listSwitches: hit(root, "[data-machine-legend]").querySelectorAll('[data-od-list-press="switch"]').length,
            status: root.querySelectorAll('[data-t="on-demand-list-status"]').length,
            side: side.querySelectorAll("section").map((part) => part.dataset.t) };
        };
        st.ui.latestOnDemand = { answer: answer([off]), at: nowMs };
        const root = render();
        const before = visible(root);
        const stand = page({ node });
        stand.doc.fire("click", { target: hit(root, '[data-t="on-demand-list-switch"]') });
        await settle();
        st.ui.latestOnDemand = { answer: on, at: nowMs };
        return { before, after: visible(render()), writes: stand.log.writes, refreshes: stand.log.refreshed };
      })()''',
     '''{"before": {"checks": [0, 0], "series": ["ui-lane-head", "ui-lane-head"], "badges": [[], []],
        "switch": "false", "listSwitches": 1, "status": 0, "side": ["machine-side-disk", "machine-side-activity"]},
        "after": {"checks": [0, 0], "series": ["ui-lane-head ui-lane-c ui-lane-c--s4", "ui-lane-head"], "badges": [[], []],
        "switch": "true", "listSwitches": 1, "status": 0, "side": ["machine-side-disk", "machine-side-activity"]},
        "writes": [["/api/on-demand/group/switch", {"groupId": "<group 1>", "on": true}]], "refreshes": 1}''',
     "На странице с записанным ответом переключатель находится в списке групп. При включении цвет меняется только у подписи карты группы. "
     "В обоих состояниях скрыты значок под картой и пояснение под заголовком группы. В боковой колонке два раздела."),

    ("words_six_languages", '',
     '''await (async () => { const M = await D.allMessages();
        const keys = Object.keys(M.en).filter((k) => k.startsWith("onDemand")).concat("machineOnDemandTitle", "machineHolders");
        const holes = (text) => [...String(text).matchAll(/\\{(\\w+)[},]/g)].map((m) => m[1]).sort().join(",");
        const langs = ["en", "ru", "es", "de", "zh", "ar"];
        const missing = [], mismatched = [];
        for (const k of keys) {
          for (const code of langs) {
            const text = M[code]?.[k];
            if (!text) { missing.push(`${code}.${k}`); continue; }
            if (holes(text) !== holes(M.en[k])) mismatched.push(`${code}.${k}`);
          }
        }
        const said = (code, key, vars) => D.translate(code, key, vars);
        return { count: keys.length, missing, mismatched,
          requests: langs.map((code) => [0, 1, 3].map((n) => said(code, "onDemandListRequests", { n }))),
          minutes: langs.map((code) => [said(code, "onDemandMinutes", { n: 2 }), said(code, "onDemandMinutes", { n: 11 })]),
          noRoom: [said("ru", "onDemandWhyNoRoom", { card: 0 }), said("zh", "onDemandWhyNoRoom", { card: 0 })],
          holders: langs.map((code) => said(code, "machineHolders", { count: 2 })),
          page: t("onDemandReading") }; })()''',
     '''{"count": 122, "missing": [], "mismatched": [],
        "requests": [["0 requests", "1 request", "3 requests"], ["0 запросов", "1 запрос", "3 запроса"],
          ["0 solicitudes", "1 solicitud", "3 solicitudes"], ["0 Anfragen", "1 Anfrage", "3 Anfragen"],
          ["0 个请求", "1 个请求", "3 个请求"], ["لا طلب", "طلب واحد", "3 طلبات"]],
        "minutes": [["2 min", "11 min"], ["2 мин", "11 мин"], ["2 min", "11 min"], ["2 min", "11 min"], ["2 分", "11 分"], ["دقيقتين", "11 دقيقة"]],
        "noRoom": ["ждёт: на GPU 0 не осталось места", "在等待：显卡 0 上没有空间了"],
        "holders": ["Assemblies: 2", "Сборок: 2", "Ensamblajes: 2", "Zusammenstellungen: 2", "组装数：2", "التجميعات: 2"],
        "page": "Reading the groups…"}''',
     "Список групп и очередь используют шесть словарей с одинаковыми параметрами и формами числа каждого языка."),

]


def main():
    code = js_run("js on-demand", "_js_on_demand_probe.mjs", PREAMBLE, PINS)
    if code == 0:
        print(f"js on-demand OK: настоящий модуль в node, {len(PINS)} пинов групп и сборок по запросу")
    return code


if __name__ == "__main__":
    sys.exit(main())
