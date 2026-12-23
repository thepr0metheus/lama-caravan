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
import { El, seen } from "./_js_dom.mjs";
// The module ends with its one singleton `ON_DEMAND`, made when it is imported, and the singleton asks for `document` — in the browser
// the page's own, here the empty one of the stand: every view of a pin gets its own doc, and nothing is painted before a pin asks for it.
globalThis.document ||= { querySelector: () => null, querySelectorAll: () => [], addEventListener: () => {}, createElement: () => ({ setAttribute: () => {} }) };
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const { ACTIVITY_SEEN: BEAT } = await j("topology-activity.js");
const I = await j("i18n.js");
const D = await j("i18n-data.js");
const st = await j("state.js");
const { OnDemand, OnDemandGroup, OnDemandWaits, OnDemandSwap } = await j("on-demand.js");
const { OnDemandRefusal } = await j("on-demand-cell.js");
const { BOARD_CLOCK } = await j("board-clock.js");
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

// A press happens on what the code drew: the pin finds the button in the markup the screen wrote and fires on it. A target made up by
// the pin answers whatever selector the code asks for, and a button whose press the handler cannot find passes (the live board found
// one on 2026-11-30: «Собрать группу» carried its `data-t` hook but not the attribute the view listens for, and did nothing).
const drawn = (html) => { const root = new El(); root.innerHTML = html; return root; };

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

#: What the page says of the refusals the pins keep (HELD, GROUP_OFF above), and of a switched-off group nobody was refused by.
HELD_WORDS = "c1 would start on GPU 1, which the on-demand group g1a2b3c4d holds while it is on: run it on another card, or switch the group off first."
GROUP_OFF_WORDS = "c2 is in the on-demand group g1a2b3c4d, which is off: switch the group on, and it puts its assemblies on its cards itself."
OFF_WORDS = "The on-demand group is off. Switch it on, and the caravan puts the model on its card itself when somebody writes to it."
SILENT_WORDS = "The machine does not answer: no model on it changes now."
NOTHING = {"seen": "", "why": None, "presses": [], "on": None}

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

    ("wait_names_no_room_nobody_weighed", '',
     '''await (async () => { const free = (waiting, over = {}) => { const g = swapGroup({ waiting: { goes: { card: 1, reason: "busy" }, waits: { reason: "free", card: 1, expectSeconds: null }, ...waiting }, ...over }); return g.whyWords(g.member("c2")); };
        const says = () => [free({ lastRun: UNMEASURED }), free({ lastRun: { ...RUN, state: "stale" } }, { holders: [{ cellId: "c1", since: 892 }, { cellId: "c4", since: 892 }] }),
          free({ lastRun: UNMEASURED, goes: { card: 1, reason: "free" } }, { holders: [] }), free({ waits: { reason: "free", card: 1, expectSeconds: 23.7 } })];
        await I.setLang("ru"); try { return says(); } finally { await I.setLang("en"); } })()''',
     '''["запустится рядом с qwen4: сколько памяти ей нужно — не измеряли", "запустится рядом с qwen4, gemma: сколько памяти ей нужно — не измеряли",
        "на карте есть место: сколько займёт старт — не измеряли", "на карте есть место: старт займёт ≈24 с"]''',
     "#746, Important 1: на карте другая модель, а сколько нужно ждущей, не знает никто. Правило запускает её рядом, контроллер говорит `free`, и "
     "«Маршрутизация» с подсказкой в списке группы писали «на карте есть место» — этого никто не измерял. negative: карта пуста, или модель помещается "
     "рядом по замеру, — слова прежние"),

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
          quieterInSlice: said(swapGroup({ ...both, other: idle(200), holders: [both.holders[0], { cellId: "c4", since: 900 }] })),
          draining: swapSaid(swapGroup({ since: 600, holder: idle(300), waiting: { waits: { reason: "draining", card: 1, holder: "c1", since: 995 } } }))[1] }; })()''',
     '''{"s7": ["Swap on GPU 1 · after qwen4 answers and 10 s of quiet", "waits: no room left on GPU 1"],
        "s15": ["Swap on GPU 1 · after qwen4 answers and 10 s of quiet", "waits: no room left on GPU 1"],
        "s16": [null, "waits: no room left on GPU 1"], "hour": [null, "waits: no room left on GPU 1"],
        "neighbourAnswers": [null, "waits: no room left on GPU 1"], "neighbourInSlice": [null, "waits: no room left on GPU 1"],
        "quieterInSlice": ["Swap on GPU 1 · not sooner than in 3:20", "waits: no room left on GPU 1"],
        "draining": "Swap on GPU 1 · after qwen4 answers"}''',
     "#743, ревью !1221 (F2): срок qwen4 прошёл, а контроллер всё говорит «нет места» — её памяти ждущей модели мало, и перестановки не будет. "
     "Через 15 с (3 чтения групп) полоса уходит, стоит строка «ждёт: на GPU 1 не осталось места»; 7 и 15 с назад — полоса ещё стоит. "
     "Соседка по карте ничего не меняет: правило взвешивает ту, что молчит дольше всех, и пока она стоит, соседку не трогает — отвечает ли gemma "
     "или идёт её отрезок. negative: контроллер уже решил перестановку (`draining`) — полоса есть; соседка молчит дольше, а её отрезок ещё идёт — "
     "правило взвесит её, когда он кончится, и полоса считает до этой минуты (#746, Important 5)"),

    ("the_rule_keeps_everybody", '',
     """(() => { const keeps = (g, id = "c2") => OnDemandSwap.keeps(g, g.member(id)), late = { since: 100, holder: idle(300) };
        const stand = (over) => keeps(twoCards({ c1: 100, c4: 100, holder: idle(300), other: idle(300), ...over }));
        const mistral = (reason, card) => [cell("c5", "mistral", { lastRun: RUN, queue: { waiting: 1, waitingSince: 950, running: 0, lastDoneAt: null }, waits: { reason, card, first: "c2" }, cardFit: { takes: [card] } })];
        return { late: keeps(swapGroup(late)), stillComing: keeps(swapGroup()), noTakes: keeps(swapGroup({ ...late, waiting: { cardFit: null } })),
          off: keeps(swapGroup({ ...late, on: false })), markFailed: keeps(swapGroup({ ...late, waiting: { mark: "failed" } })), holderRow: keeps(swapGroup(late), "c1"), nobody: keeps(swapGroup(late), "c9"),
          noCard: keeps(swapGroup({ ...late, waiting: { waits: { reason: "no-room", card: null } } })), otherCard: keeps(swapGroup({ ...late, waiting: { waits: { reason: "no-room", card: 0 } } })),
          draining: keeps(swapGroup({ ...late, waiting: { waits: { reason: "draining", card: 1, holder: "c1", since: 995 } } })),
          both: stand(), oneMoves: stand({ c4: 730, other: idle(900) }), outsider: stand({ other: { ...idle(300), lastRun: UNMEASURED }, heldBy: [{ cellId: "cX", name: "outsider", cards: [1] }] }),
          onlyOutsiders: stand({ heldBy: [{ cellId: "cX", name: "outsider", cards: [0, 1] }] }), anothersCard: stand({ more: mistral("no-room", 1) }), behindThis: stand({ more: mistral("behind", 1) }) }; })()""",
     """{"late": true, "stillComing": false, "noTakes": true, "off": false, "markFailed": false, "holderRow": false, "nobody": false, "noCard": false, "otherCard": false, "draining": false,
        "both": true, "oneMoves": false, "outsider": true, "onlyOutsiders": false, "anothersCard": false, "behindThis": true}""",
     "#746, Important 5: «никого не снимет» верно, только когда правило взвесило всех, кого может снять, на каждой карте, что берёт ждущую. Карту сборки вне группы оно обходит — "
     "она не в счёт. negative: на второй карте есть кого снять, или вторую карту раньше ждёт mistral — после неё очередь дойдёт и сюда; ждёт не места, нет карты, группа выключена"),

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

    ("start_words_of_an_assembly", '',
     """(() => { const off = (over = {}) => group({ on: false, ...over });
        const stand = (record, { shown = [group({ on: true })], viewer = false } = {}) => { const s = page({ viewer, node: nodeWith(record === undefined ? {} : { c1: record, c2: record }) });
          st.ui.latestOnDemand = { answer: answer(shown), at: nowMs }; return s; };
        const draw = (s, id = "c1") => { const root = drawn(s.view.startHtml(id)); const why = root.querySelector('[data-t="on-demand-cell-refusal"]');
          return { seen: seen(root), why: why && [why.getAttribute("data-t-state"), why.getAttribute("role")], presses: root.querySelectorAll("button").map(seen),
            on: root.querySelector("[data-od-enable]") && [root.hit("[data-od-enable]").dataset.odEnable, root.hit("[data-od-enable]").dataset.odGroup] }; };
        const outside = [group({ on: true, cells: group().cells.filter((c) => c.cellId !== "c1") })];
        const next = stand(HELD); const first = draw(next).why !== null; next.view.node = () => nodeWith({ c1: null });
        return { bare: stand(undefined).view.startHtml("c1"), member: draw(stand(undefined)), nulled: draw(stand(null)), outside: draw(stand(undefined, { shown: outside })),
          refused: draw(stand(HELD)), refusedOutside: draw(stand(HELD, { shown: outside })), refusedNoGroup: draw(stand(HELD, { shown: [] })), refusedViewer: draw(stand(HELD, { viewer: true })),
          plain: draw(stand({ error: "no room", at: 1 })), gone: [first, draw(next).seen],
          off: draw(stand(undefined, { shown: [off()] }), "c2"), offRefused: draw(stand(GROUP_OFF, { shown: [off()] }), "c2"), offOther: draw(stand({ error: "no room", at: 1 }, { shown: [off()] }), "c2"),
          offViewer: draw(stand(GROUP_OFF, { shown: [off()], viewer: true }), "c2"), offViewerPlain: draw(stand(undefined, { shown: [off()], viewer: true }), "c2").seen,
          onAgain: draw(stand(GROUP_OFF), "c2").presses, unsaid: draw(stand(undefined, { shown: [group({ on: undefined })] }), "c2").seen,
          goneMember: draw(stand(undefined, { shown: [off({ cells: [cell("c9", "Old", { gone: "no such assembly" })] })] }), "c9").seen,
          noNode: page({ noNode: true }).view.startHtml("c1"), unread: (() => { const s = stand(HELD); st.ui.latestOnDemand = undefined; return draw(s).seen; })() }; })()""",
     json.dumps({"bare": "", "member": NOTHING, "nulled": NOTHING, "outside": NOTHING,
                 "refused": {"seen": HELD_WORDS, "why": ["onDemandStartHeld", None], "presses": [], "on": None},
                 "refusedOutside": {"seen": HELD_WORDS, "why": ["onDemandStartHeld", None], "presses": [], "on": None},
                 "refusedNoGroup": {"seen": HELD_WORDS, "why": ["onDemandStartHeld", None], "presses": [], "on": None},
                 "refusedViewer": {"seen": HELD_WORDS, "why": ["onDemandStartHeld", None], "presses": [], "on": None},
                 "plain": {"seen": "no room", "why": ["plain", None], "presses": [], "on": None}, "gone": [True, ""],
                 "off": {"seen": f"{OFF_WORDS} Enable group", "why": None, "presses": ["Enable group"], "on": ["c2", "g1a2b3c4d"]},
                 "offRefused": {"seen": f"{GROUP_OFF_WORDS} Enable group", "why": ["onDemandStartGroupOff", None], "presses": ["Enable group"], "on": ["c2", "g1a2b3c4d"]},
                 "offOther": {"seen": f"no room {OFF_WORDS} Enable group", "why": ["plain", None], "presses": ["Enable group"], "on": ["c2", "g1a2b3c4d"]},
                 "offViewer": {"seen": GROUP_OFF_WORDS, "why": ["onDemandStartGroupOff", None], "presses": [], "on": None}, "offViewerPlain": "",
                 "onAgain": [], "unsaid": "", "goneMember": "", "noNode": "", "unread": HELD_WORDS}),
     "над разговором сборки (#746, Т11): строки «Группа по запросу · … · сборка в группе» с «Убрать из группы» и «В группу» нет ни у сборки группы, ни у сборки вне её;"
     " последний отказ старта (#360) стоит там же словами страницы, а без ключа — фразой контроллера, у сборки группы, вне группы и на машине без групп, и зрителю;"
     " role=alert нет: это состояние, которое держит контроллер, и уходит оно с его ответом. У сборки выключенной группы администратор видит «Включить группу» — с"
     " отказом «группа выключена» его словами, иначе строкой, что даст включение; negative: зрителю, сборке включённой группы, исчезнувшей записи и группе старого"
     " контроллера без слова «включена» кнопки нет"),

    ("enable_press_of_an_assembly", '',
     """await (async () => { const stand = (over = {}) => { const s = page({ node: nodeWith({ c2: GROUP_OFF }), ...over }); st.ui.latestOnDemand = { answer: answer([group({ on: false })]), at: nowMs };
          s.view.refresh = async () => { s.log.refreshed += 1; return true; }; return s; };
        const press = async (s) => { s.view.doc.fire("click", { target: drawn(s.view.startHtml("c2")).hit("[data-od-enable]") }); for (let i = 0; i < 6; i += 1) await settle(); };
        const ok = stand(); await press(ok);
        const kept = stand({ refuseAsk: true }); await press(kept);
        const refused = stand({ refuse: "GPU 1 is held by Basalt" }); await press(refused); const note = drawn(refused.view.startHtml("c2")).querySelector('[data-t="on-demand-cell-note"]');
        const twice = stand(); let agree; twice.view.ask = (words) => { twice.log.asks.push(words); return new Promise((done) => { agree = done; }); };
        const button = drawn(twice.view.startHtml("c2")).hit("[data-od-enable]"); twice.view.doc.fire("click", { target: button }); twice.view.doc.fire("click", { target: button }); agree(false); await settle();
        const on = refused; st.ui.latestOnDemand = { answer: answer([group({ on: true })]), at: nowMs }; const plain = drawn(on.view.startHtml("c2"));
        return { ok: [ok.log.asks, ok.log.writes], kept: kept.log.writes, refused: note && [seen(note), note.getAttribute("role")], twice: twice.log.asks.length, noteOn: plain.querySelector('[data-t="on-demand-cell-note"]') }; })()""",
     json.dumps({"ok": [[f"GPU 1 · RTX 5090 · {GROUP_OFF_WORDS}"], [["/api/on-demand/group/switch", {"groupId": "g1a2b3c4d", "on": True}]]], "kept": [],
                 "refused": ["GPU 1 is held by Basalt", "alert"], "twice": 1, "noteOn": None}),
     "«Включить группу» у сборки спрашивает, называет карты группы, и только с согласием включает её; отказ контроллера стоит под кнопкой с role=alert;"
     " второе нажатие, пока первое ждёт ответа, второго вопроса не задаёт"),

    ("talk_of_an_assembly", '',
     """(() => { const past = 500; BOARD_CLOCK.hear(Date.now() / 1000 + past); const at = BOARD_CLOCK.now();
        const loading = group({ on: true, cells: [cell("c1", "Qwen4", { mark: "open", goes: { card: 1, reason: "on" } }),
            cell("c2", "Qwen3.8", { lastRun: RUN, goes: { card: 1, reason: "on" }, waits: { reason: "starting", card: 1, since: at - 12, expectSeconds: 23.7 } }),
            cell("c3", "gemma", { goes: { card: 1, reason: "on" } })],
          switch: { state: "starting", holders: [], next: "c2", since: at - 12, history: [], lanes: [{ card: 1, state: "starting", holders: [], next: "c2", since: at - 12 }] } });
        const stand = (over = {}, shown = [loading]) => { const s = page(over); st.ui.latestOnDemand = { answer: answer(shown), at: nowMs }; return (id) => { const talk = s.view.talk(id); return talk && [talk.state, seen(drawn(talk.html())), seen(drawn(talk.waitHtml()))]; }; };
        const phased = (phase) => ({ node: { ...NODE, servers: NODE.servers.map((one) => ({ ...one, phase })) } });
        const said = { loading: stand()("c2"), runs: stand(phased("running"))("c3"), byHand: stand(phased("loading"))("c3"), letGo: stand(phased("stopped"))("c3"),
          silent: stand({ node: { ...NODE, online: false } })("c2"), off: stand({}, [group({ on: false })])("c2"), outside: stand()("c7"), noNode: stand({ noNode: true })("c2"),
          unread: (() => { const s = page(); st.ui.latestOnDemand = undefined; return s.view.talk("c2"); })(), viewer: stand({ viewer: true })("c2")?.[0] };
        BOARD_CLOCK.offset = 0; return said; })()""",
     json.dumps({"loading": ["starting", "The model is coming onto GPU 1. A start takes ≈24 s.", "Loading on GPU 1 · 0:12 of ≈24 s loading ≈24 s"],
                 "runs": ["on", "", ""], "byHand": ["loading", "The model is loading on GPU 1.", ""], "letGo": ["unsaid", "", ""],
                 "silent": ["silent", SILENT_WORDS, SILENT_WORDS],
                 "off": None, "outside": None, "noNode": None, "unread": None, "viewer": "starting"}),
     "что страница говорит пишущему (#746): группа — из того же чтения, что у списка, моменты в нём считаются часами контроллера (BOARD_CLOCK), а не компьютера: часы"
     " страницы отстают на 500 с, полоса говорит 0:12; фаза — слово машины: работает, грузится, а если машина уже отпустила её, а чтение группы ещё нет, слов нет;"
     " машина молчит — так и сказано; negative: сборка выключенной группы, вне группы и без чтения — разговор прежний"),

    ("talk_by_the_machine_s_phase", '',
     """(() => { const on = { mark: "open", goes: { card: 1, reason: "on" } };
        const byHand = group({ on: true, cells: [cell("c1", "Qwen4", on), cell("c2", "Qwen3.8"), cell("c3", "gemma", on)] });
        const said = (phase) => { const s = page({ node: { ...NODE, servers: NODE.servers.map((one) => ({ ...one, phase })) } }); st.ui.latestOnDemand = { answer: answer([byHand]), at: nowMs };
          const talk = s.view.talk("c3"); return [talk.state, seen(drawn(talk.html())), talk.loads]; };
        return Object.fromEntries(["resolving", "downloading", "starting", "loading", "warming", "running", "stopped"].map((phase) => [phase, said(phase)])); })()""",
     json.dumps({**{phase: ["loading", "The model is loading on GPU 1.", True] for phase in ("resolving", "downloading", "starting", "loading", "warming")},
                 "running": ["on", "", False], "stopped": ["unsaid", "", False]}),
     "модель группы запустили руками, и группа говорит о ней «на карте»: «загружается» стоит от первой до последней фазы старта, и на «warming» тоже — у llama-server"
     " это почти вся загрузка (ревью !1227). Она же держит строку ждущего сообщения в конце загрузки, которую начало правило; negative: работает, остановлена"),

    ("refusal_frozen_answers", '',
     """(() => {
        const rows = []; const walk = (x) => { if (Array.isArray(x)) x.forEach(walk); else if (x && typeof x === "object") { if ("startRefusal" in x && "cellId" in x) rows.push(x); Object.values(x).forEach(walk); } };
        frozen.forEach(walk);
        const asNode = (row) => ({ ...NODE, servers: [row] });
        const said = (row) => { st.ui.latestOnDemand = { answer: answer([group({ cells: [cell(row.cellId, "Hotel", { mark: "open" })] })]), at: nowMs };
          return seen(drawn(page({ node: asNode(row) }).view.startHtml(row.cellId))); };
        const { startRefusal, ...old } = rows[0];
        return { enough: rows.length >= 61, allNull: rows.every((row) => row.startRefusal === null),
          readNone: rows.every((row) => OnDemandRefusal.read(asNode(row), row.cellId) === null),
          frozen: rows.map(said).filter(Boolean), kept: said({ ...rows[0], startRefusal: HELD }), noField: said(old) }; })()""",
     json.dumps({"enough": True, "allNull": True, "readNone": True, "frozen": [], "kept": HELD_WORDS, "noField": ""}),
     "Страница сборки выводит последний отказ из ответа контроллера. Замороженный ответ с null и старый ответ без поля не рисуют отказ."),

    ("gone_assembly_leaves_from_the_list", '',
     '''await (async () => {
        const withGone = group({ cells: [...group().cells, cell("c9", "Old", { gone: "no such assembly" })] });
        st.ui.latestOnDemand = { answer: answer([withGone]), at: nowMs };
        const render = (stand) => {
          return drawn(new RackLegend({ rows: stand.view.list(NODE).items() }).html());
        };
        const press = async (stand) => {
          stand.doc.fire("click", { target: render(stand).hit('[data-t="on-demand-list-leave"]') });
          await settle();
        };
        const admin = page({ stopped: { sent: false, why: "gone" } });
        const viewer = page({ viewer: true });
        const refused = page({ refuse: "no on-demand group g1a2b3c4d" });
        const goneRow = render(admin).hit('[data-t-id="c9"]');
        const canLeave = render(admin).querySelectorAll("[data-od-leave]").map((el) => el.dataset.odLeave);
        await press(admin);
        await press(refused);
        const warning = render(refused).hit('[data-t="on-demand-list-refused"]');
        refused.log.refuse = null;
        await press(refused);
        return { canLeave, viewer: render(viewer).querySelectorAll("[data-od-leave]").length,
          gone: goneRow.getAttribute("data-t-state"), writes: admin.log.writes, asks: admin.log.asks,
          refreshed: admin.log.refreshed, back: await (async () => {
            // The assembly came back between the drawing and the press: it is asked about as one that stops, and a stop that failed is said in the list.
            const back = page({ stopped: { ok: false, error: "no scout has reported" } });
            const press = render(back).hit('[data-t="on-demand-list-leave"]');
            st.ui.latestOnDemand = { answer: answer([group({ cells: [...group().cells, cell("c9", "Old")] })]), at: nowMs };
            back.doc.fire("click", { target: press });
            await settle();
            const said = [back.log.asks, back.log.writes.length, seen(render(back).hit('[data-t="on-demand-list-refused"]'))];
            st.ui.latestOnDemand = { answer: answer([withGone]), at: nowMs };
            return said; })(),
          refusal: [warning.getAttribute("role"), seen(warning)],
          cleared: !render(refused).querySelector('[data-t="on-demand-list-refused"]') }; })()''',
     '''{"canLeave": ["c9"], "viewer": 0, "gone": "gone", "writes": [["/api/on-demand/group/remove", {"groupId": "g1a2b3c4d", "cellId": "c9"}]],
        "asks": ["Take c9 out of the group? This assembly is no longer on the machine."], "refreshed": 1, "back": [["Take the assembly out of the group? It stops."], 1, "Taken out of the group, and did not stop: no scout has reported"],
        "refusal": ["alert", "The assembly did not leave the group: no on-demand group g1a2b3c4d"], "cleared": true}''',
     "Администратор удаляет запись исчезнувшей сборки в списке групп. Отказ появляется в списке и исчезает после успешного повтора."
     " Сборка вернулась между чтением и нажатием: вопрос — что она остановится, а если не остановилась — так и сказано в списке."),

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
          const side = machineSideHtml(node, []);
          return drawn(machineHeadOf(node, { side }).html());
        };
        const lane = (root, index) => root.querySelectorAll('[data-t="machine-map-lane"]').find((el) => el.dataset.tId === "gpu-" + index);
        const visible = (root) => {
          const cards = [lane(root, 0), lane(root, 1)];
          const caption = (card) => card.children.find((el) => el.getAttribute("class")?.startsWith("ui-lane-head"));
          const sw = root.hit('[data-t="on-demand-list-switch"]');
          const side = root.hit('[data-t="machine-side"]');
          return { checks: cards.map((card) => card.querySelectorAll('[role="checkbox"]').length),
            series: cards.map((card) => caption(card).getAttribute("class")),
            badges: cards.map((card) => card.querySelectorAll("span").filter((el) => el.getAttribute("class") === "ui-badge").map(seen)),
            switch: sw.getAttribute("aria-checked"), listSwitches: root.hit("[data-machine-legend]").querySelectorAll('[data-od-list-press="switch"]').length,
            status: root.querySelectorAll('[data-t="on-demand-list-status"]').length,
            side: side.querySelectorAll("section").map((part) => part.dataset.t) };
        };
        st.ui.latestOnDemand = { answer: answer([off]), at: nowMs };
        const root = render();
        const before = visible(root);
        const stand = page({ node });
        stand.doc.fire("click", { target: root.hit('[data-t="on-demand-list-switch"]') });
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
     '''{"count": 166, "missing": [], "mismatched": [],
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
