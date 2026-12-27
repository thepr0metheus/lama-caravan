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

from _js_pins import run as js_run

PREAMBLE = r"""
import "./_js_globals.mjs";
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
const { RUN_STRIPS } = await j("run-strips.js");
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
// 2026-12-22.
const RUN = { state: "measured", at: 700, healthSeconds: 23.7, vramMiB: [{ card: 1, mib: 20480 }], ramMiB: 4096 };
const swapGroup = ({ slice = 5, since = 892, holder = {}, waiting = {}, other = {}, more = [], holders = null, lanes = null, ...over } = {}) => new OnDemandGroup(group({
  sliceMinutes: slice,
  cells: [cell("c1", "qwen4", { mark: "open", lastRun: RUN, queue: { waiting: 0, waitingSince: null, running: 1, lastDoneAt: 990 }, ...holder }),
          cell("c2", "qwen3.8", { lastRun: RUN, queue: { waiting: 1, waitingSince: 960, running: 0, lastDoneAt: null }, waits: { reason: "no-room", card: 1 }, ...waiting }),
          cell("c4", "gemma", { mark: "open", lastRun: RUN, queue: { waiting: 0, waitingSince: null, running: 1, lastDoneAt: 900 }, ...other }), ...more],
  switch: { state: "steady", holders: holders || [{ cellId: "c1", since }], next: null, since: null, history: [], ...(lanes ? { lanes } : {}) },
  ...over }), NOW);
// Who leaves the card for the waiting qwen3.8 and the first moment each may, in the controller's words (`place` of its row, issue #751:
// `Place::json`, rust/crates/admin/src/fleet/on_demand/place.rs); `nobody` — why none does.
const leaves = (ats, { card = 1, alone = false } = {}) => ({ place: { card, leaves: Object.entries(ats).map(([cellId, at]) => ({ cellId, at })),
  at: Object.keys(ats).length ? Math.max(...Object.values(ats)) : null, why: null, alone } });
const nobody = (why, cells) => ({ place: { card: 1, leaves: [], at: null, why, alone: false, ...(cells ? { cells } : {}) } });
// What the strip says of the waiting qwen3.8: its phase, its head (the words a reader sees and its name for the screen reader) and its
// parts — each its look, its words and how much of it is filled (null: no fill, its length is not known). null — no strip.
const idle = (lastDoneAt) => ({ queue: { waiting: 0, waitingSince: null, running: 0, lastDoneAt } });
const swapSaid = (g, id = "c2") => { const s = OnDemandSwap.of(g, g.member(id)); return s && [s.phase, s.head, s.parts.map((p) => [p.look, p.words, p.fill])]; };
const laneOf = (card, cellId, since, over = {}) => ({ card, state: "steady", holders: [{ cellId, since }], next: null, since: null, ...over });
const reading = (shown, now = NOW) => OnDemand.of(answer(shown), now);
const groupsOf = (shown, now = NOW) => reading(shown, now).forHost("hotel");
// The machine as the controller's topology answer gives it, with the last refused start of some assemblies (issue #360, the controller's #346):
// `refusals` maps an assembly's id to its `startRefusal` — a record, or null for «no refusal»; an assembly not in the map has no such field at
// all, as on a controller of before #346.
const nodeWith = (refusals = {}) => ({ ...NODE, servers: NODE.servers.map((one) => (one.cellId in refusals ? { ...one, startRefusal: refusals[one.cellId] } : one)) });
// What the controller keeps (rust/crates/admin/src/fleet/start_refusal.rs): the refusal's own answer, `{error, key, params}`, and `at`.
const HELD = { error: "Flash-Basalt would start on GPU 1", key: "onDemandStartHeld", params: { cell: "Flash-Basalt", cards: "GPU 1", group: "GPU 1" }, at: 900 };
const GROUP_OFF = { error: "Mini-Q4 is in the group, which is off", key: "onDemandStartGroupOff", params: { cell: "Mini-Q4", group: "GPU 1" }, at: 900 };

// A press happens on what the code drew: the pin finds the button in the markup the screen wrote and fires on it. A target made up by
// the pin answers whatever selector the code asks for, and a button whose press the handler cannot find passes (the live board found
// one on 2026-11-30: «Собрать группу» carried its `data-t` hook but not the attribute the view listens for, and did nothing).
const drawn = (html) => { const root = new El(); root.innerHTML = html; return root; };

const page = (over = {}) => {
  const listeners = new Map();
  const doc = {
    addEventListener: (type, fn) => listeners.set(type, fn),
    querySelector: () => (over.drawer ? {} : null),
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
HELD_WORDS = "Flash-Basalt would start on GPU 1, which the on-demand group GPU 1 holds while it is on: run it on another card, or switch the group off first."
GROUP_OFF_WORDS = "Mini-Q4 is in the on-demand group GPU 1, which is off: switch the group on, and it puts its assemblies on its cards itself."
OFF_WORDS = "The on-demand group is off. Switch it on, and the caravan puts the model on its card itself when somebody writes to it."
SILENT_WORDS = "The machine does not answer: no model on it changes now."
NOTHING = {"seen": "", "why": None, "presses": [], "on": None}

PINS = [
    ("wrong_machine", '',
     '''OnDemandWaits.words({ reason: "failed", error: "other machine", key: "driverOtherMachine", params: { host: "Studio", other: "Lab" } })''',
     '{"key":"driverOtherMachine","vars":{"host":"Studio","other":"Lab"}}',
     "группа передаёт для перевода причину отказа и оба имени"),
    ("wait_reasons", '',
     '''(() => { const names = (id) => ({ c1: "Flash-Basalt", c2: "Mini-Q4" })[id] || "?";
        const w = (reason, over = {}) => OnDemandWaits.words({ reason, ...over }, names);
        return { failed: w("failed", { error: "no room on the card" }), stopped: w("failed", { error: "c2 was stopped while it was loading", stopped: true }), starting: w("starting", { expectSeconds: 29.5 }),
          startingNo: w("starting", { expectSeconds: null }), draining: w("draining", { holder: "c1" }), drainingMany: w("draining", { holder: "c1", holders: ["c1", "c2"] }), leaving: w("leaving", { next: "c2" }),
          behind: w("behind", { first: "c1" }), free: w("free", { expectSeconds: 47 }), freeNo: w("free", {}),
          noRoom: w("no-room", { card: 0 }), noCard: w("no-room", { card: null }),
          missing: w("unreported", { card: 0 }), unknown: w("teleport"), none: w(null), noReason: w(undefined), noNames: w("draining", { holder: "cX" }) }; })()''',
     '''{"failed": {"key": "onDemandWhyFailed", "vars": {"why": "no room on the card"}},
        "stopped": {"key": "onDemandWhyStopped", "vars": {}},
        "starting": {"key": "onDemandWhyStarting", "vars": {"time": "≈30\u00a0s"}},
        "startingNo": {"key": "onDemandWhyStartingNoTime", "vars": {}},
        "draining": {"key": "onDemandWhyDraining", "vars": {"name": "Flash-Basalt"}},
        "drainingMany": {"key": "onDemandWhyDrainingMany", "vars": {"names": "Flash-Basalt, Mini-Q4"}},
        "leaving": {"key": "onDemandWhyLeaving", "vars": {"name": "Mini-Q4"}},
        "behind": {"key": "onDemandWhyBehind", "vars": {"name": "Flash-Basalt"}},
        "free": {"key": "onDemandWhyFree", "vars": {"time": "≈47\u00a0s"}},
        "freeNo": {"key": "onDemandWhyFreeNoTime", "vars": {}},
        "noRoom": {"key": "onDemandWhyNoRoom", "vars": {"card": 0}},
        "noCard": {"key": "onDemandWhyNoRoomNoCard", "vars": {}},
        "missing": {"key": "onDemandTalkMissUnreported", "vars": {"card": 0}},
        "unknown": {"key": "onDemandWhyUnknown", "vars": {"reason": "teleport"}},
        "none": null, "noReason": null, "noNames": {"key": "onDemandWhyDraining", "vars": {"name": "?"}}}''',
     "известные причины названы. Без номера карты или оценки старта фраза обходится без них. Неизвестная причина показана как пришла. "
     "При отсутствии причины возвращается null"),

    ("wait_names_the_memory_that_is_short", '',
     """await (async () => { const names = (id) => ({ c1: "Qwen4", c2: "gemma" })[id] || "", GIB = 1024;
        const ram = { of: "ram", needMiB: 36 * GIB, leftMiB: 34 * GIB }, card = { of: "card", needMiB: 30.5 * GIB, leftMiB: 24 * GIB };
        const says = (over, reason = "no-room") => { const said = OnDemandWaits.words({ reason, card: 1, ...over }, names), of = said.detail || said; return t(of.key, of.vars); };
        const all = () => [says({ lacks: [ram], without: ["c1"] }), says({ lacks: [card], without: ["c1"] }), says({ lacks: [ram, card], without: ["c1", "c2"] }),
          says({ lacks: [{ ...ram, needMiB: 36 * GIB + 1, leftMiB: 36 * GIB - 1 }], without: ["c1"] }), says({ lacks: [{ ...ram, needMiB: 3 * GIB, leftMiB: 2.4 * GIB }], without: ["c1"] }),
          says({ lacks: [{ of: "ram" }] }), says({ lacks: [{ of: "card" }] }), says({ lacks: [{ of: "ram" }, { of: "card" }] }), says({ lacks: [ram], without: [] }), says({ lacks: [] }), says({}),
          says({ lacks: [{ of: "ram" }], holder: "c1", why: "no-room" }, "draining"), says({ lacks: [{ of: "card" }], holder: "c1", why: "no-room" }, "draining"), says({ holder: "c1", why: "no-room" }, "draining")];
        const en = all(); await I.setLang("ru"); try { return { ru: all(), en, shape: OnDemandWaits.words({ reason: "no-room", card: 1, lacks: [ram], without: ["c1"] }, names) }; } finally { await I.setLang("en"); } })()""",
     """{"ru": ["ждёт: нужно 36\u00a0ГиБ ОЗУ, без Qwen4 будет 34", "ждёт: нужно 30,5\u00a0ГиБ на GPU 1, без Qwen4 будет 24",
               "ждёт: нужно 36\u00a0ГиБ ОЗУ, без Qwen4, gemma будет 34; нужно 30,5\u00a0ГиБ на GPU 1, без Qwen4, gemma будет 24", "ждёт: нужно 36,1\u00a0ГиБ ОЗУ, без Qwen4 будет 35,9", "ждёт: нужно 3\u00a0ГиБ ОЗУ, без Qwen4 будет 2,4",
               "ждёт: машине не хватает ОЗУ", "ждёт: на GPU 1 не осталось места", "ждёт: машине не хватает ОЗУ, и на GPU 1 не осталось места", "ждёт: машине не хватает ОЗУ",
               "ждёт: на GPU 1 не осталось места", "ждёт: на GPU 1 не осталось места", "ждёт: машине не хватает ОЗУ", "ждёт: на GPU 1 не осталось места", "ждёт: на GPU 1 не осталось места"],
        "en": ["waits: needs 36\u00a0GiB of RAM, without Qwen4 there would be 34", "waits: needs 30.5\u00a0GiB on GPU 1, without Qwen4 there would be 24",
               "waits: needs 36\u00a0GiB of RAM, without Qwen4, gemma there would be 34; needs 30.5\u00a0GiB on GPU 1, without Qwen4, gemma there would be 24", "waits: needs 36.1\u00a0GiB of RAM, without Qwen4 there would be 35.9", "waits: needs 3\u00a0GiB of RAM, without Qwen4 there would be 2.4",
               "waits: the machine is short of RAM", "waits: no room left on GPU 1", "waits: the machine is short of RAM, and no room is left on GPU 1", "waits: the machine is short of RAM",
               "waits: no room left on GPU 1", "waits: no room left on GPU 1", "waits: the machine is short of RAM", "waits: no room left on GPU 1", "waits: no room left on GPU 1"],
        "shape": {"key": "onDemandWhyLacks", "vars": {"lacks": "нужно 36\u00a0ГиБ ОЗУ, без Qwen4 будет 34"}}}""",
     "#755: машине не хватало 2 ГиБ ОЗУ, а строка писала «на GPU 1 не осталось места». Названа та память, о которой говорит контроллер (`waits.lacks`), и рядом 2 числа: сколько нужно и сколько будет "
     "без тех, кого он назвал (`without`). Мало обеих — названы обе. Близкие числа не читаются одинаково: нужное округлено вверх, остаток вниз. Дробь пишется по языку страницы: 30,5 по-русски, 30.5 по-английски. Чисел нет — слова без чисел, и у «карты уступают» "
     "тоже. negative: контроллер не назвал память или он старый — слова прежние"),

    ("wait_names_the_turn_of_one_too_large_at_work", '',
     """await (async () => { const names = (id) => ({ c1: "sierra", c2: "inkling" })[id] || "", GIVES = { holder: "c1", why: "at-work" };
        const lacks = [{ of: "card", needMiB: 16882, leftMiB: 16706 }], unsaid = [{ of: "card" }];
        const says = (over, reason = "at-work") => { const said = OnDemandWaits.words({ reason, card: 1, ...over }, names), of = said.detail || said; return t(of.key, of.vars); };
        const all = () => [says({ lacks, beside: ["c1"] }), says({ lacks, beside: ["c1", "c2"] }), says({ lacks: unsaid, beside: ["c1"] }),
          says({ lacks, beside: ["c1"], ...GIVES }, "draining"), says({ lacks: unsaid, beside: ["c1"], ...GIVES }, "draining")];
        const en = all(); await I.setLang("ru"); try { return { ru: all(), en }; } finally { await I.setLang("en"); } })()""",
     """{"ru": ["ждёт своей очереди: в работе ей нужно 16,5\u00a0ГиБ на GPU 1, рядом с sierra останется 16,3",
               "ждёт своей очереди: в работе ей нужно 16,5\u00a0ГиБ на GPU 1, рядом с sierra, inkling останется 16,3",
               "ждёт своей очереди: в работе ей не хватит памяти GPU 1 рядом с sierra",
               "ждёт своей очереди: в работе ей нужно 16,5\u00a0ГиБ на GPU 1, рядом с sierra останется 16,3",
               "ждёт своей очереди: в работе ей не хватит памяти GPU 1 рядом с sierra"],
        "en": ["waits its turn: at work it needs 16.5\u00a0GiB on GPU 1, beside sierra there would be 16.3",
               "waits its turn: at work it needs 16.5\u00a0GiB on GPU 1, beside sierra, inkling there would be 16.3",
               "waits its turn: at work GPU 1 has too little memory for it beside sierra",
               "waits its turn: at work it needs 16.5\u00a0GiB on GPU 1, beside sierra there would be 16.3",
               "waits its turn: at work GPU 1 has too little memory for it beside sierra"]}""",
     "#761: для старта места хватает, а в работе обе на карте не поместятся. Это не «на карте не осталось места»: модель ждёт свою очередь. Названы числа, которыми считал контроллер "
     "(`waits.lacks`), и те, кто мешает (`waits.beside`). Чисел нет — слова без чисел. У «карты уступают» та же причина (`waits.why`)"),

    ("both_cards_and_their_residents", '',
     """(() => { const g = swapGroup({ cards: [0, 1], lanes: [{ card: 0, holders: [{ cellId: "c1" }] }, { card: 1, holders: [{ cellId: "c4" }] }],
        waiting: { cardFit: { pair: [1, 0] }, waits: { reason: "behind", card: 0, first: "c1" } } }); return g.why(g.member("c2")); })()""",
     """{"key":"onDemandTalkOnMany","vars":{"card":"1, 0","names":"qwen4, gemma"}}""",
     "#772: For a pair, name both occupied cards and their residents."),

    ("behind_a_resident_or_a_request", '',
     """(() => { const why = (first) => { const g = swapGroup({ waiting: { waits: { reason: "behind", card: 1, first } } }); return g.why(g.member("c2")); };
        return [why("c1"), why("c4")]; })()""",
     """[{"key":"onDemandWhyOccupied","vars":{"name":"qwen4"}},{"key":"onDemandWhyBehind","vars":{"name":"gemma"}}]""",
     "#772: A resident holds the card. Only another waiting assembly can be ahead in the queue."),

    ("a_measurement_is_missing_for_these_settings", '',
     """await (async () => { const g = swapGroup({ waiting: { lastRun: STALE, ...leaves({ c1: 1010 }, { alone: true }) } });
        const words = [];
        try { for (const [lang, settings] of Object.entries({ en: "settings", de: "Einstellungen", es: "configuración", zh: "设置", ar: "الإعدادات" })) {
          await I.setLang(lang); words.push(g.whyWords(g.member("c2")).includes(settings));
        } return words; } finally { await I.setLang("en"); } })()""",
     """[true,true,true,true,true]""",
     "#772: A run may have been measured before the settings changed."),

    ("wait_names_who_leaves_for_an_unknown_size", '',
     """await (async () => { const says = (waiting) => { const g = swapGroup({ waiting: { lastRun: UNMEASURED, goes: { card: 1, reason: "busy" }, ...waiting } }); return g.whyWords(g.member("c2")); };
        const all = () => [says(leaves({ c1: 1010 }, { alone: true })), says(leaves({ c1: 1010, c4: 1192 }, { alone: true })), says(leaves({ c1: 1010 })),
          says({ place: null }), says({ ...leaves({}), waits: { reason: "free", card: 1, expectSeconds: null } }), says({ ...leaves({ c1: 1010 }, { alone: true }), waits: { reason: "behind", card: 1, first: "c4" } })];
        await I.setLang("ru"); try { return all(); } finally { await I.setLang("en"); } })()""",
     """["сначала Караван снимет qwen4, потом запустит эту: сколько памяти ей нужно — не измеряли",
        "сначала Караван снимет qwen4, gemma, потом запустит эту: сколько памяти ей нужно — не измеряли",
        "ждёт: на GPU 1 не осталось места", "ждёт: на GPU 1 не осталось места", "на карте есть место: сколько займёт старт — не измеряли", "уступает очередь: gemma ждёт дольше"]""",
     "#751, уточнение 16: сколько памяти нужно ждущей, никто не измерил — Караван сначала снимает всех, кто на карте, и «Маршрутизация» с подсказкой в списке группы называет их "
     "по слову контроллера (`place.alone`). До правки стояло «запустится рядом с qwen4». negative: размер известен, контроллер ещё ничего не обещает (`place: null`), "
     "место есть, очередь за другой — слова прежние"),

    ("wait_says_nobody_leaves_for_it_again", '',
     """await (async () => { const says = (waiting) => { const g = swapGroup({ waiting: { mark: "failed", waits: { reason: "failed", error: "CUDA error: out of memory" }, goes: { card: null, reason: "failed" }, ...waiting } }); return g.whyWords(g.member("c2")); };
        await I.setLang("ru"); try { return [says(nobody("failed")), says({ place: undefined })]; } finally { await I.setLang("en"); } })()""",
     """["не стартует: CUDA error: out of memory · Караван больше не снимает ради неё другие модели: поменяйте её настройки или выключите и включите группу",
        "не стартует: CUDA error: out of memory"]""",
     "#751, уточнение 15: модель неизвестного размера не поместилась и на свободной карте — ради неё больше никого не снимают (`place.why: failed`). Строка говорит и причину, и "
     "что делать. negative: обычный отказ на 30 с — только причина"),

    ("wait_says_when_a_long_refusal_ends", '',
     """await (async () => { const FELL = { reason: "failed", error: "CUDA error: out of memory" }, STOPPED = { reason: "failed", error: "c2 was stopped while it was loading", stopped: true };
        const says = (waits, over = {}, clock = NOW) => { const g = swapGroup({ waiting: { mark: "failed", waits, goes: { card: null, reason: "failed" }, ...over } }); g.now = clock; return g.whyWords(g.member("c2")); };
        const all = () => [says({ ...FELL, retryAt: NOW + 600 }), says({ ...FELL, retryAt: NOW + 600 }, {}, null), says({ ...FELL, retryAt: NOW + 30 }), says(FELL), says({ ...FELL, retryAt: null }, nobody("failed")), says({ ...STOPPED, retryAt: NOW + 30 })];
        const en = all(); await I.setLang("ru"); try { return { ru: all(), en }; } finally { await I.setLang("en"); } })()""",
     """{"ru": ["не стартует: CUDA error: out of memory · первый запрос после 00:26 запустит её снова", "не стартует: CUDA error: out of memory", "не стартует: CUDA error: out of memory", "не стартует: CUDA error: out of memory",
               "не стартует: CUDA error: out of memory · Караван больше не снимает ради неё другие модели: поменяйте её настройки или выключите и включите группу", "остановлена, пока загружалась"],
        "en": ["will not start: CUDA error: out of memory · the first request after 12:26 AM starts it again", "will not start: CUDA error: out of memory", "will not start: CUDA error: out of memory", "will not start: CUDA error: out of memory",
               "will not start: CUDA error: out of memory · the caravan takes no other model off for it any more: change its settings, or switch the group off and on", "stopped while it was loading"]}""",
     "#755: модель, упавшая дважды подряд, получает отказ на 10 минут, и строка называет час, после которого запрос запустит её снова (`waits.retryAt`). Остановленную человеком называет остановленной, "
     "а не «не стартует». negative: обычный отказ на 30 с, страница без часов, отказ без часа и отказ без срока (`null`) — слова прежние"),

    ("wait_names_a_silent_machine", '',
     """await (async () => { const SILENT = { mark: "silent", goes: { card: null, reason: "silent" }, waits: { reason: "silent", machine: "sabre", since: NOW - 400 } };
        const at = (clock) => { const g = swapGroup({ waiting: SILENT }); g.now = clock; return g; }, says = (clock) => { const g = at(clock); return g.whyWords(g.member("c2")); };
        const words = {}; for (const code of ["ru", "en"]) { await I.setLang(code); words[code] = [says(NOW), says(NOW + 2 * 86400)]; } await I.setLang("en");
        const g = at(NOW), unheard = says(null); return { ...words, noClock: unheard.includes("sabre") && !unheard.includes("NaN"), failed: g.failed(g.member("c2")), strip: swapSaid(g) }; })()""",
     """{"ru": ["машина sabre молчит с 00:10: запросы к её моделям сразу получают отказ", "машина sabre молчит с 01.01, 00:10: запросы к её моделям сразу получают отказ"],
        "en": ["the machine sabre has not answered since 12:10 AM: requests to its models are refused at once", "the machine sabre has not answered since 1/1, 12:10 AM: requests to its models are refused at once"],
        "noClock": true, "failed": false, "strip": null}""",
     "#761: машина молчит — названа она и с какого часа, а если не с сегодня, то и число. Это не «не стартует» и не «группа выключена»: сбоя модели нет, полосы перестановки тоже"),

    ("waits_how_an_estimate_reads", '',
     '[OnDemandWaits.approx(29.5), OnDemandWaits.approx(0), OnDemandWaits.approx(null), OnDemandWaits.approx(-5)]',
     '["≈30\u00a0s", "", "", ""]',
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
     "дописывал второй, и строка писала «стартует: ≈≈30\u00a0с» (#592). Пин обходит все словари каталога, поэтому и новый язык попадётся"),

    ("swap_strip_counts_down_the_group_slice", '',
     '''(() => { const at = (slice, since, over = {}) => swapGroup({ slice, since, waiting: leaves({ c1: since + slice * 60 }), ...over });
        return { five: swapSaid(at(5, 892)), two: swapSaid(at(2, 892)), twoLater: swapSaid(at(2, 950)), clockLater: swapSaid(new OnDemandGroup(at(2, 950).raw, NOW + 1)) }; })()''',
     '''{"five": ["slice", "Swap on GPU 1 · not sooner than in 3:12",
                  [["slice", "qwen4 on the card 1:48 of 5:00", 36], ["answer", "qwen4 answers", null], ["load", "loading ≈24\u00a0s", null]]],
        "two": ["slice", "Swap on GPU 1 · not sooner than in 0:12",
                [["slice", "qwen4 on the card 1:48 of 2:00", 90], ["answer", "qwen4 answers", null], ["load", "loading ≈24\u00a0s", null]]],
        "twoLater": ["slice", "Swap on GPU 1 · not sooner than in 1:10",
                     [["slice", "qwen4 on the card 0:50 of 2:00", 41.7], ["answer", "qwen4 answers", null], ["load", "loading ≈24\u00a0s", null]]],
        "clockLater": ["slice", "Swap on GPU 1 · not sooner than in 1:09",
                       [["slice", "qwen4 on the card 0:51 of 2:00", 42.5], ["answer", "qwen4 answers", null], ["load", "loading ≈24\u00a0s", null]]]}''',
     "#743: пока идёт отрезок, полоса пишет «не раньше чем через M:SS» и показывает, сколько qwen4 уже на карте (`holders[].since`) из поля группы "
     "«Отрезок, мин» (`sliceMinutes`). Срок говорит контроллер (`place`, #751); секунда часов страницы убавляет отсчёт на секунду. negative: постоянные "
     "5 мин вместо поля дают «1:48 из 5:00» и при отрезке 2 мин"),

    ("swap_strip_names_everybody_who_leaves", '',
     '''(() => { const two = (c1, c4, ats, over = {}) => swapSaid(swapGroup({ holders: [{ cellId: "c1", since: c1 }, { cellId: "c4", since: c4 }], other: idle(900), waiting: leaves(ats), ...over }));
        const drain = { reason: "draining", card: 1, holder: "c4", holders: ["c4", "c1"], since: 990, why: "no-room", expectSeconds: 23.7 };
        return { lastSlice: two(892, 800, { c4: 1100, c1: 1192 }), otherSlice: two(600, 900, { c1: 1010, c4: 1200 }), over: two(600, 700, { c4: 1000, c1: 1010 }),
          noPause: two(600, 700, { c4: 1000, c1: 1000 }, { waitSeconds: 0 })[1], alike: two(700, 850, { c1: 1150, c4: 1150 })[2][0][1],
          draining: two(600, 700, {}, { waiting: { waits: drain } }) }; })()''',
     '''{"lastSlice": ["slice", "Swap on GPU 1 · not sooner than in 3:12",
                       [["slice", "qwen4 on the card 1:48 of 5:00", 36], ["answer", "gemma, qwen4 answer", null], ["load", "loading ≈24\u00a0s", null]]],
        "otherSlice": ["slice", "Swap on GPU 1 · not sooner than in 3:20",
                       [["slice", "gemma on the card 1:40 of 5:00", 33.3], ["answer", "qwen4, gemma answer", null], ["load", "loading ≈24\u00a0s", null]]],
        "over": ["answer", "Swap on GPU 1 · after gemma, qwen4 answer and 10\u00a0s of quiet",
                 [["slice", "slice of 5:00 over", 100], ["answer", "gemma, qwen4 answer", null], ["load", "loading ≈24\u00a0s", null]]],
        "noPause": "Swap on GPU 1 · after gemma, qwen4 answer", "alike": "gemma on the card 2:30 of 5:00",
        "draining": ["answer", "Swap on GPU 1 · after gemma, qwen4 answer",
                     [["slice", "slice of 5:00 over", 100], ["answer", "gemma, qwen4 answer", null], ["load", "loading ≈24\u00a0s", null]]]}''',
     "#751, уточнение 6: карту отдают две модели. Полоса называет обеих, как их назвал контроллер, а срок берёт самый поздний: отрезок идёт у той, что уходит последней. "
     "Оба отрезка прошли — «после ответов» обеих, без отсчёта; контроллер уже решил (`holders`) — то же без паузы. Сроки поровну — отрезок той, что пришла позже. "
     "До правки полоса называла одну и её срок"),

    ("swap_strip_after_the_slice_names_the_holder_without_time", '',
     '''(() => { const draining = { reason: "draining", card: 1, holder: "c1", since: 990, why: "no-room", expectSeconds: 23.7 };
        const lanes = [{ card: 1, state: "draining", holders: [{ cellId: "c1", since: 600 }], next: "c2", since: 990 }];
        const passed = swapSaid(swapGroup({ since: 600, waiting: leaves({ c1: 1010 }) })), quiet = swapSaid(swapGroup({ since: 600, holder: idle(995), waiting: leaves({ c1: 1005 }) }));
        const drain = swapSaid(swapGroup({ waiting: { waits: draining }, lanes }));
        return { passed, quiet, drain, clock: [passed, quiet, drain].map((said) => /\\d:\\d\\d/.test(said[1])) }; })()''',
     '''{"passed": ["answer", "Swap on GPU 1 · after qwen4 answers and 10\u00a0s of quiet",
                    [["slice", "slice of 5:00 over", 100], ["answer", "qwen4 answers", null], ["load", "loading ≈24\u00a0s", null]]],
        "quiet": ["answer", "Swap on GPU 1 · after qwen4 answers and 10\u00a0s of quiet",
                   [["slice", "slice of 5:00 over", 100], ["answer", "qwen4 answers", null], ["load", "loading ≈24\u00a0s", null]]],
        "drain": ["answer", "Swap on GPU 1 · after qwen4 answers",
                   [["slice", "slice of 5:00 over", 100], ["answer", "qwen4 answers", null], ["load", "loading ≈24\u00a0s", null]]],
        "clock": [false, false, false]}''',
     "#743, #744: отрезок прошёл — карта переходит только после ответа qwen4 и паузы её агента, конец ответа заранее неизвестен: полоса пишет "
     "«после ответа qwen4 и 10\u00a0с тишины» без отсчёта, отвечает qwen4 или пауза уже идёт (последний ответ 5\u00a0с назад). Контроллер уже решил "
     "перестановку (`draining`: qwen4 доводит ответы) — паузы он больше не ждёт, и полоса пишет «после ответа qwen4»"),

    ("swap_strip_says_the_pause_the_group_asks_for", '',
     '''[0, 45, 90].map((waitSeconds) => swapSaid(swapGroup({ since: 600, waitSeconds, waiting: leaves({ c1: 1000 + waitSeconds }) }))[1])''',
     '''["Swap on GPU 1 · after qwen4 answers", "Swap on GPU 1 · after qwen4 answers and 45\u00a0s of quiet",
        "Swap on GPU 1 · after qwen4 answers and 1:30 of quiet"]''',
     "#744: пауза в словах полосы — поле группы «Ждать своего агента, с» (`waitSeconds`), а не постоянные 10 с: 0 — о паузе ни слова, "
     "45 — «45 с тишины», 90 — «1:30 тишины»"),

    ("swap_strip_counts_to_the_moment_the_controller_says", '',
     '''(() => { const at = (c1, over) => swapSaid(swapGroup({ slice: 2, since: 885, waiting: leaves({ c1 }), ...over }))[1];
        return { pauseEndsLater: at(1008, { holder: idle(998) }), sliceEndsLater: at(1005, { holder: idle(990) }), aStopThatFailed: at(1027, { holder: idle(990) }),
          answers: at(1010), queued: at(1010, { holder: { queue: { waiting: 1, waitingSince: 999, running: 0, lastDoneAt: 990 } } }) }; })()''',
     '''{"pauseEndsLater": "Swap on GPU 1 · not sooner than in 0:08", "sliceEndsLater": "Swap on GPU 1 · not sooner than in 0:05",
        "aStopThatFailed": "Swap on GPU 1 · not sooner than in 0:27", "answers": "Swap on GPU 1 · not sooner than in 0:05", "queued": "Swap on GPU 1 · not sooner than in 0:05"}''',
     "#744, #751: до конца отрезка 5 с, но «не раньше чем» берёт миг из слова контроллера: пауза агента кончится через 8 с, или после неудачной остановки правило ждёт ещё 27 с. "
     "qwen4 отвечает или ждёт её запрос — её миг едет вместе с часами (контроллер каждый раз говорит «сейчас + 10\u00a0с»), и полоса считает до конца отрезка: он стоит на месте, "
     "и карта раньше него не уйдёт. negative: отсчёт до мига отвечающей прыгал бы с 0:05 обратно на 0:10 при каждом чтении"),

    ("swap_strip_loading_by_the_last_start", '',
     '''(() => { const starting = (since, expectSeconds) => swapGroup({ waiting: { waits: { reason: "starting", card: 1, since, expectSeconds } },
          holders: [], lanes: [{ card: 1, state: "starting", holders: [], next: "c2", since }] });
        return { early: swapSaid(starting(993, 23.7)), late: swapSaid(starting(960, 23.7)), unmeasured: swapSaid(starting(993, null)),
          parts: [starting(993, 23.7), starting(993, null)].map((g) => OnDemandSwap.of(g, g.member("c2")).parts.length) }; })()''',
     '''{"early": ["load", "Loading on GPU 1 · 0:07 of ≈24\u00a0s", [["load", "loading ≈24\u00a0s", 29.5]]],
        "late": ["load", "Longer than usual · GPU 1 · 0:40", [["load", "last start ≈24\u00a0s", 100]]],
        "unmeasured": ["load", "Loading on GPU 1 · 0:07, the last start was not measured", [["load", "loading: not measured", null]]],
        "parts": [1, 1]}''',
     "#743, решение координатора: загрузка идёт — у полосы одна часть, загрузка qwen3.8, ориентир — её прошлый старт (`expectSeconds`, "
     "`lastRun.healthSeconds` 23,7 с). Ответ не говорит, уходила ли перед стартом другая модель, поэтому отрезка и ответа нет. "
     "Без замера старта загрузка без заливки и сказана словами, а не нулём"),

    ("swap_strip_outlasts_the_previous_start", '',
     '''await (async () => { await I.setLang("ru");
        try {
          const group = swapGroup({ waiting: { waits: { reason: "starting", card: 0, since: 1000, expectSeconds: 27 } } });
          const at = (now) => swapSaid(new OnDemandGroup(group.raw, now));
          const steps = [1026, 1027, 1028, 1079].map(at);
          group.member("c2").waits = null;
          return [...steps, at(1080)];
        } finally { await I.setLang("en"); } })()''',
     '''[["load", "Загрузка на GPU 0 · 0:26 из ≈27\u00a0с", [["load", "загрузка ≈27\u00a0с", 96.3]]],
         ["load", "Загрузка на GPU 0 · 0:27 из ≈27\u00a0с", [["load", "загрузка ≈27\u00a0с", 100]]],
         ["load", "Дольше обычного · GPU 0 · 0:28", [["load", "прошлый запуск ≈27\u00a0с", 100]]],
         ["load", "Дольше обычного · GPU 0 · 1:19", [["load", "прошлый запуск ≈27\u00a0с", 100]]], null]''',
     "#772: only after the previous duration has passed, keep that measurement inside the full bar and count time up until ready"),

    ("swap_strip_promises_no_swap_the_controller_does_not", '',
     '''(() => { const go = leaves({ c1: 1192 }), passed = { since: 600, holder: idle(995) };
        const said = (waiting, over = {}) => swapSaid(swapGroup({ waiting: { ...go, ...waiting }, ...over }));
        const line = (waiting) => { const g = swapGroup({ ...passed, waiting }); return [swapSaid(g), g.whyWords(g.member("c2"))]; };
        return { control: said({})[0], noRoom: line(nobody("no-room")), unmeasured: line(nobody("unmeasured", ["c1"])), notSaidYet: line({ place: null }), before751: line({}), besideThem: line(leaves({})),
          behind: said({ waits: { reason: "behind", card: 1, first: "c4" } }), free: said({ waits: { reason: "free", card: 1, expectSeconds: 23.7 } }),
          failed: said({ mark: "failed", waits: { reason: "failed", error: "no room" } }), markFailed: said({ mark: "failed" }),
          holderRow: swapSaid(swapGroup({ waiting: go }), "c1"), noCard: said({ waits: { reason: "no-room", card: null } }), noWait: said({ waits: null }),
          off: said({}, { on: false }), noClock: swapSaid(new OnDemandGroup(swapGroup({ waiting: go }).raw)), noSlice: said({}, { slice: null }), noSince: said({}, { since: null }) }; })()''',
     '''{"control": "slice", "noRoom": [null, "waits: no room left on GPU 1"], "unmeasured": [null, "waits: no room left on GPU 1"], "notSaidYet": [null, "waits: no room left on GPU 1"],
        "before751": [null, "waits: no room left on GPU 1"], "besideThem": [null, "waits: no room left on GPU 1"],
        "behind": null, "free": null, "failed": null, "markFailed": null,
        "holderRow": null, "noCard": null, "noWait": null, "off": null, "noClock": null, "noSlice": null, "noSince": null}''',
     "#743, #751: полоса не обещает перестановку, о которой контроллер не сказал. Места мало и без всех (`no-room`), модель на карте не измерена (`unmeasured`), слова ещё нет "
     "(`place: null`) или его нет вовсе — стоит строка причины. До правки страница считала сама, и полоса стояла ещё 15 с. negative: уступает очередь, место есть, старт не удался, "
     "строка самой qwen4, нет карты, никто не ждёт, группа выключена, нет часов, отрезка или прихода на карту — полосы нет"),

    ("swap_strip_of_one_too_large_at_work", '',
     '''(() => { const of = (reason, waiting = {}) => { const g = swapGroup({ waiting: { waits: { reason, card: 1, lacks: [{ of: "card" }], beside: ["c1"] }, ...leaves({ c1: 1192 }), ...waiting } }); return [swapSaid(g), g.whyWords(g.member("c2"))]; };
        const [strip, why] = of("at-work"), unsaid = of("at-work", { place: null });
        return { same: JSON.stringify(strip) === JSON.stringify(of("no-room")[0]), head: strip[1], why, unsaid }; })()''',
     '''{"same": true, "head": "Swap on GPU 1 · not sooner than in 3:12", "why": "waits its turn: at work GPU 1 has too little memory for it beside qwen4",
        "unsaid": [null, "waits its turn: at work GPU 1 has too little memory for it beside qwen4"]}''',
     "#761: у новой причины та же перестановка и та же полоса. negative: контроллер ещё не сказал, кто уйдёт (`place: null`), — полосы нет, стоит строка причины"),

    ("swap_strip_names_the_card_the_controller_names", '',
     '''(() => { const two = (over, waiting) => swapSaid(swapGroup({ cards: [0, 1], other: idle(900), lanes: [laneOf(0, "c1", 990), laneOf(1, "c4", 730)], waiting: { waits: { reason: "no-room", card: over.card }, ...leaves(over.ats, { card: over.card }), ...waiting } }));
        return { gpu1: two({ card: 1, ats: { c4: 1030 } }), gpu0: two({ card: 0, ats: { c1: 1290 } })[1] }; })()''',
     '''{"gpu1": ["slice", "Swap on GPU 1 · not sooner than in 0:30",
                       [["slice", "gemma on the card 4:30 of 5:00", 90], ["answer", "gemma answers", null], ["load", "loading ≈24\u00a0s", null]]],
        "gpu0": "Swap on GPU 0 · not sooner than in 4:50"}''',
     "#743, ревью !1221 (F1), #751: группа на двух картах. Какая освободится раньше, решает контроллер (`place.card`); полоса называет её, модель на ней и её отрезок"),

    ("swap_strip_says_the_number_of_its_card", '',
     '''[0, 3].map((card) => { const head = (waits, since = 892, at = 1192) =>
          swapSaid(swapGroup({ cards: [card], lanes: [laneOf(card, "c1", since)], waiting: { waits: { card, ...waits }, ...leaves({ c1: at }, { card }) } }))[1];
        return [head({ reason: "no-room" }), head({ reason: "no-room" }, 600, 1010), head({ reason: "draining", holder: "c1", since: 995 }),
          head({ reason: "starting", since: 993, expectSeconds: 23.7 }), head({ reason: "starting", since: 993, expectSeconds: null })]; })''',
     '''[["Swap on GPU 0 · not sooner than in 3:12", "Swap on GPU 0 · after qwen4 answers and 10\u00a0s of quiet", "Swap on GPU 0 · after qwen4 answers",
         "Loading on GPU 0 · 0:07 of ≈24\u00a0s", "Loading on GPU 0 · 0:07, the last start was not measured"],
        ["Swap on GPU 3 · not sooner than in 3:12", "Swap on GPU 3 · after qwen4 answers and 10\u00a0s of quiet", "Swap on GPU 3 · after qwen4 answers",
         "Loading on GPU 3 · 0:07 of ≈24\u00a0s", "Loading on GPU 3 · 0:07, the last start was not measured"]]''',
     "#743, ревью !1221 (M3): в словах полосы стоит номер карты из ответа контроллера — GPU 0 и GPU 3, в каждом из пяти её видов"),

    ("swap_strip_says_a_name_as_text", '',
     r"""(() => { const holder = { name: '<img src=x onerror="alert(1)">' }, draining = { reason: "draining", card: 1, holder: "c1", since: 995 };
        return [swapGroup({ holder, waiting: leaves({ c1: 1192 }) }), swapGroup({ since: 600, holder, waiting: leaves({ c1: 1010 }) }), swapGroup({ holder, waiting: { waits: draining } })]
          .map((g) => OnDemandSwap.of(g, g.member("c2")).html())
          .map((html) => [html.includes("<img"), html.split("&lt;img src=x onerror=&quot;alert(1)&quot;&gt;").length - 1]); })()""",
     '[[false, 6], [false, 6], [false, 6]]',
     "#743, ревью !1221 (M3): имя модели пишет человек, полоса говорит его текстом. Разметка в имени не попадает в страницу ни из заголовка (слова, "
     "подсказка, имя для экранного чтеца), ни из частей. Имя целиком стоит в каждом из 6 мест, где полоса его называет"),

    ("swap_strip_words_in_russian", '',
     '''await (async () => { await I.setLang("ru");
        try { return [swapGroup({ slice: 2, since: 892, waiting: leaves({ c1: 1012 }) }), swapGroup({ since: 600, waiting: leaves({ c1: 1010 }) }),
          swapGroup({ holders: [{ cellId: "c1", since: 600 }, { cellId: "c4", since: 600 }], waiting: leaves({ c1: 1000, c4: 1010 }) }),
          swapGroup({ waiting: { waits: { reason: "starting", card: 1, since: 993, expectSeconds: 23.7 } }, holders: [] })]
          .map((g) => swapSaid(g)); } finally { await I.setLang("en"); } })()''',
     '''[["slice", "Перестановка на GPU 1 · не раньше чем через 0:12",
         [["slice", "qwen4 на карте 1:48 из 2:00", 90], ["answer", "ответ qwen4", null], ["load", "загрузка ≈24\u00a0с", null]]],
        ["answer", "Перестановка на GPU 1 · после ответа qwen4 и 10\u00a0с тишины",
         [["slice", "отрезок 5:00 прошёл", 100], ["answer", "ответ qwen4", null], ["load", "загрузка ≈24\u00a0с", null]]],
        ["answer", "Перестановка на GPU 1 · после ответов qwen4, gemma и 10\u00a0с тишины",
         [["slice", "отрезок 5:00 прошёл", 100], ["answer", "ответы qwen4, gemma", null], ["load", "загрузка ≈24\u00a0с", null]]],
        ["load", "Загрузка на GPU 1 · 0:07 из ≈24\u00a0с", [["load", "загрузка ≈24\u00a0с", 29.5]]]]''',
     "#743, #744: слова полосы по-русски — как в решениях владельца 22.12.2026: «не раньше чем через M:SS», «после ответа qwen4 и 10 с "
     "тишины», без отсчёта. Уходят две — «после ответов», обе по именам (#751)"),

    ("swap_strip_cut_words_are_whole_in_the_hover", '',
     r"""(() => { // Each line the style may cut, as drawn: its hover and the words it shows, the unit's no-break space with them.
        const words = (html) => html.replace(/<[^>]*>/g, " ").replace(/ +/g, " ").trim();
        const lines = (g) => [...OnDemandSwap.of(g, g.member("c2")).html().matchAll(/<(?:div class="pb-swap-head"|span class="pb-swap-part )([^>]*)>(.*?)<\/(?:div|span)>/g)]
          .map(([, attrs, inner]) => [/ title="([^"]*)"/.exec(attrs)?.[1] ?? null, words(inner)]);
        const drawn = [swapGroup({ since: 892, waiting: leaves({ c1: 1192 }) }), swapGroup({ since: 600, waiting: leaves({ c1: 1010 }) }),
          swapGroup({ waiting: { waits: { reason: "starting", card: 1, since: 993, expectSeconds: 23.7 } }, holders: [] })].map(lines);
        return [drawn.map((rows) => rows.length), drawn.flat().filter(([hover, shown]) => hover !== shown), drawn[1][0]]; })()""",
     '[[4, 4, 2], [], ["Swap on GPU 1 · after qwen4 answers and 10\u00a0s of quiet", "Swap on GPU 1 · after qwen4 answers and 10\u00a0s of quiet"]]',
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
     '''{"keyed": {"words": "Flash-Basalt would start on GPU 1, which the on-demand group GPU 1 holds while it is on: run it on another card, or switch the group off first.", "key": "onDemandStartHeld"},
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

    ("talk_after_a_fresh_ready_report", '',
     """(() => {
       const node = {...NODE, lastSeen: 42, servers: NODE.servers.map(s => ({...s,phase:"warming"}))};
       const {view} = page({node});
       const fresh = group({on:true,cells:[cell("c3","Iris",{goes:{card:1,reason:"on"},run:{state:"ready",card:1}})]});
       st.ui.latestOnDemand = {answer:answer([fresh]),seen:42,at:nowMs};
       const talk = () => view.talk("c3").state;
       const now = talk(); node.lastSeen++; return [now,talk()];
     })()""", '["on","loading"]',
     "#772: the explicit readiness read after a reply supersedes the old warming phase until the next machine report"),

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
            marks: root.querySelectorAll('[data-t="on-demand-list-switch-refused"]').length, foot: seen(root.hit('[data-t="on-demand-list-end"]')),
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
        "switch": "false", "listSwitches": 1, "marks": 0, "foot": "", "side": ["machine-side-disk", "machine-side-activity"]},
        "after": {"checks": [0, 0], "series": ["ui-lane-head ui-lane-c ui-lane-c--s4", "ui-lane-head"], "badges": [[], []],
        "switch": "true", "listSwitches": 1, "marks": 0, "foot": "", "side": ["machine-side-disk", "machine-side-activity"]},
        "writes": [["/api/on-demand/group/switch", {"groupId": "<group 1>", "on": true}]], "refreshes": 1}''',
     "На странице с записанным ответом переключатель находится в списке групп. При включении цвет меняется только у подписи карты группы. "
     "В обоих состояниях скрыт значок под картой, у переключателя нет знака «!», а внизу группы нет слов. В боковой колонке два раздела."),

    ("the_day_of_the_strips", '',
     '''await (async () => { const { ask } = RUN_STRIPS, asked = [], patched = [];
        const opens = async (over) => { const stand = page(over); RUN_STRIPS.host = ""; stand.view.patch = () => patched.push(over.name);
          stand.doc.fire("builds-open", {}); await settle(); await settle(); };
        RUN_STRIPS.ask = async (host) => { asked.push(host); return { revision: "", runs: [], gaps: [], since: 900, heard: 990, speaks: 180 }; };
        try { await opens({ name: "open", drawer: true }); await opens({ name: "no machine", drawer: true, noNode: true }); await opens({ name: "closed" }); }
        finally { RUN_STRIPS.ask = ask; RUN_STRIPS.host = ""; }
        return { asked, patched }; })()''',
     '''{"asked": ["hotel"], "patched": ["open"]}''',
     "#737: полосы за сутки живут в списке групп. Открыли ящик — страница спросила сутки машины, которую он показывает, и дописала их на месте. "
     "negative: машины на странице нет или ящик закрыт — вопроса нет"),

    ("words_six_languages", '',
     '''await (async () => { const M = await D.allMessages();
        // The keys a machine refuses the files of an assembly by (issue #763): each has words here, or the page shows its English sentence.
        const machine = [...readFileSync(process.env.JS_ROOT + "/../../rust/crates/rules/src/group_copies.rs", "utf8").matchAll(/&'static str = "(model\\w+)"/g)].map((m) => m[1]);
        const keys = Object.keys(M.en).filter((k) => k.startsWith("onDemand")).concat("machineOnDemandTitle", "machineHolders", machine);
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
        return { count: keys.length, missing, mismatched, machine: Object.fromEntries(machine.map((k) => [k, holes(M.en[k])])),
          requests: langs.map((code) => [0, 1, 3].map((n) => said(code, "onDemandListRequests", { n }))),
          minutes: langs.map((code) => [said(code, "onDemandMinutes", { n: 2 }), said(code, "onDemandMinutes", { n: 11 })]),
          noRoom: [said("ru", "onDemandWhyNoRoom", { card: 0 }), said("zh", "onDemandWhyNoRoom", { card: 0 })],
          lacks: langs.map((code) => said(code, "modelDiskNoRoom", { need: 60, free: 31, reserve: 20, missing: 29 }).match(/[^.。]*[.。]$/)[0].trim()),
          holders: langs.map((code) => said(code, "machineHolders", { count: 2 })),
          page: t("onDemandReading") }; })()''',
     '''{"count": 202, "missing": [], "mismatched": [],
        "machine": {"modelDiskNoRoom": "free,missing,need,reserve", "modelLibrarySilent": "", "modelFileNotInLibrary": "file", "modelFolderNotListed": "file",
          "modelFileNotOurs": "file", "modelFileAndFolder": "file", "modelFolderMoving": ""},
        "requests": [["0 requests", "1 request", "3 requests"], ["0 запросов", "1 запрос", "3 запроса"],
          ["0 solicitudes", "1 solicitud", "3 solicitudes"], ["0 Anfragen", "1 Anfrage", "3 Anfragen"],
          ["0 个请求", "1 个请求", "3 个请求"], ["لا طلب", "طلب واحد", "3 طلبات"]],
        "minutes": [["2\u00a0min", "11\u00a0min"], ["2\u00a0мин", "11\u00a0мин"], ["2\u00a0min", "11\u00a0min"], ["2\u00a0min", "11\u00a0min"], ["2\u00a0分", "11\u00a0分"], ["دقيقتين", "11\u00a0دقيقة"]],
        "noRoom": ["ждёт: на GPU 0 не осталось места", "在等待：显卡 0 上没有空间了"],
        "lacks": ["Even without the old copies, 29\u00a0GiB are missing.", "Даже если убрать старые копии, не хватит 29\u00a0ГиБ.", "Incluso sin las copias antiguas faltan 29\u00a0GiB.", "Auch ohne die alten Kopien fehlen 29\u00a0GiB.", "即使移除旧副本，仍差 29\u00a0GiB。", "حتى بعد إزالة النسخ القديمة ينقص 29\u00a0GiB."],
        "holders": ["Assemblies: 2", "Сборок: 2", "Ensamblajes: 2", "Zusammenstellungen: 2", "组装数：2", "التجميعات: 2"],
        "page": "Reading the groups…"}''',
     "Список групп и очередь используют шесть словарей с одинаковыми параметрами и формами числа каждого языка. #763: у каждого ключа, которым машина "
     "отказывает в файлах сборки, есть слова на 6 языках, иначе человек читает её английскую фразу. Сколько места не хватает, машина "
     "считает уже без старых копий, которые можно убрать, и слова отказа говорят это: иначе по числам в той же фразе выходит другой итог"),

]


def main():
    code = js_run("js on-demand", "_js_on_demand_probe.mjs", PREAMBLE, PINS)
    if code == 0:
        print(f"js on-demand OK: настоящий модуль в node, {len(PINS)} пинов групп и сборок по запросу")
    return code


if __name__ == "__main__":
    sys.exit(main())
