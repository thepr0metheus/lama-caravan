#!/usr/bin/env python3
"""On-demand group readings, assembly membership and the machine's group controls.

The tests use the real modules in Node. They cover queue reasons on Routing,
assembly membership and start refusals, and the machine's rendering and group
switch against the controller's frozen answers. The small HTML parser presses
buttons the page actually draws.

Run: python3 scripts/test_js_on_demand.py
"""
import sys

from _js_pins import run as js_run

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
const { OnDemand, OnDemandGroup, OnDemandWaits } = await j("on-demand.js");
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
        const keys = ["onDemandWhyStarting", "onDemandWhyFree", "onDemandListStart", "onDemandListStartStale"];
        const doubled = [];
        for (const file of fs.readdirSync(dir).filter((f) => f.endsWith(".js")).sort()) {
          const words = (await import(pathToFileURL(dir + file).href)).default;
          const lang = file.slice(0, -3);
          for (const key of keys) if (String(words?.[key] ?? "").includes("\u2248")) doubled.push(lang + "." + key);
        }
        return doubled; })()""",
     "[]",
     "ни один из четырёх ключей времени не добавляет своего знака приближения: его ставит одна `OnDemandWaits.approx`, а словарь "
     "дописывал второй, и строка писала «стартует: ≈≈30 с» (#592). Пин обходит все словари каталога, поэтому и новый язык попадётся"),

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
     '''{"count": 112, "missing": [], "mismatched": [],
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
