#!/usr/bin/env python3
"""Value snapshot: the on-demand groups of a machine in the list beside its lanes (static/js/on-demand-list.js) and the presses of that list
(static/js/on-demand-view.js) — issue #455, screen 1 of the mockup of #453 (docs/mockups/453-on-demand-groups.html), accepted by the owner on
2026-12-02.

A group is a section of the list «Running» heads: its head names its card as the lanes name it, its assemblies stand in it once each — in the
order on the card, waiting, standing —, with the state sharing the name's line (#467). A gone assembly keeps a line with its leave press.
The list ends with a press that makes a group on each card no group holds, with no window; the group's figures and its delete are in its «⋯».
Pinned by value with the real modules in node and the real
words of en.js and ru.js, each claim with its negative:

  * what an assembly does, in one word and in its line: on the card, giving up its place, coming onto the card, waiting for room, waiting
    with how many requests and how long, failed, standing with only its name, gone from the fleet; the order of the section by state; the
    Russian lines are the mockup's own;
  * the items the list draws: a head with the card's name and the «⋯» for an administrator, a row per assembly — the list's own row of it, or a
    row of its name that picks nothing for one the machine does not list —, a foot that ends the section, a drop hint over the rows during a
    drag, and a press per card no group holds; keys that say what each item is, so the list's live patch writes an item anew when that
    changes; a viewer reads the same section with no press in it;
  * absences said: groups not read yet and a controller that does not answer are a line where the groups stand, never a machine with no group;
    a machine that reported no card says nothing while nothing is read;
  * the panel of the figures: the group's own, or what was typed and not saved, within the controller's ranges; shut while a press is on the
    wire; the words of a refusal under the head and under the press, on the machine it was asked for only;
  * the line written in place on the beat: words, state, look and hover, each only where it changed. Active rows read the same clock
    for 6 s of name and 3 s of status, including after a redraw. Hover, focus, menu, figures and drag hold the visible face;
  * the presses: make a group (`create` with the card, no assembly), the panel opened and closed, the figures sent as `change`, delete asked
    first; one press at a time, a refusal in the controller's words — the page's own where it keyed them (`onDemandCardTaken`) —, a viewer's
    press sends nothing; the reading taken again and the page drawn again after each write.

Run: python3 scripts/test_js_on_demand_list.py
"""
import json
import sys

from _js_pins import run as js_run

PREAMBLE = r"""
import "./_js_globals.mjs";
import { IconSnapshot } from "./_icon_snapshot.mjs";
IconSnapshot.useNames();
import { pathToFileURL } from "node:url";
// The view module ends with its singleton `ON_DEMAND`, which asks for `document` on import: the stand's empty one; every pin makes its own view.
globalThis.document ||= { querySelector: () => null, querySelectorAll: () => [], addEventListener: () => {}, createElement: () => ({ setAttribute: () => {} }) };
globalThis.__stubValues ||= {};
globalThis.__stubValues["topology-activity.ACTIVITY_SEEN"] = new Set();
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const I = await j("i18n.js");
const st = await j("state.js");
const { OnDemand, OnDemandGroup } = await j("on-demand.js");
const { OnDemandList, OnDemandMember } = await j("on-demand-list.js");
const { OnDemandPlaces } = await j("on-demand-member.js");
const { OnDemandCarry, OnDemandDrop } = await j("on-demand-drop.js");
const { OnDemandView } = await j("on-demand-view.js");
const { RackLegend } = await j("ui-parts.js");
const { CellCall } = await j("cell-call.js");
const { LastStop } = await j("last-stop.js");
const { MachineHeadLive } = await j("machine-head.js");
// The key of the place an assembly is dropped into a group ends with a sum of its markup (`dropItem`): read up to its state.
const keyOf = (item) => String(item.key).replace(/^(od-drop:[^:]+:[a-z]+|od:[^:]+:\d+:\d+):.*$/, "$1");
// The words a reader sees: the tags out, the entities the markup escapes read back.
const strip = (html) => String(html).replace(/<[^>]*>/g, " ").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"')
  .replace(/&#39;/g, "'").replace(/&amp;/g, "&").replace(/\s+/g, " ").trim();

// The clock of every reading: 1000 s. The resident took the card at 848 and the waiting request came at 986.
const NOW = 1000;
const NODE = { id: "hotel", name: "sabre", gpus: [{ index: 0, name: "NVIDIA GeForce RTX 3090" }, { index: 1, name: "NVIDIA GeForce RTX 5090" }] };
const MEASURED = (seconds) => ({ state: "measured", healthSeconds: seconds, at: 900, vramMiB: [{ card: 1, mib: 20480 }], ramMiB: 4096 });
const cell = (id, name, over = {}) => ({ cellId: id, output: "mm:" + id, name, mark: "held", lastRun: { state: "unmeasured" },
  queue: { waiting: 0, running: 0, waitingSince: null, lastDoneAt: null }, waits: null, ...over });
const LANE = { card: 1, state: "steady", holders: [{ cellId: "c1", since: 848 }], next: null, since: null };
const group = ({ lane = LANE, cells = null, ...over } = {}) => ({
  id: "g1a2b3c4d", hostId: "hotel", cards: [1], sliceMinutes: 5, waitSeconds: 10, createdAt: 900, on: true, heldBy: [],
  cells: cells || [cell("c1", "Flash-Basalt", { mark: "open", lastRun: MEASURED(30) }),
                   cell("c2", "Flash-Strata", { lastRun: MEASURED(43), queue: { waiting: 1, running: 0, waitingSince: 986, lastDoneAt: null },
                                                waits: { reason: "free", card: 1, expectSeconds: 43 } }),
                   cell("c3", "Mini-Llama", { lastRun: MEASURED(8) })],
  switch: { ...lane, lanes: [lane] }, admits: [], ...over });
const answer = (groups) => ({ ok: true, groups });
// What the controller says of the machine's assemblies outside the group (`admits`, issue #454): c7 may join; c8 starts on two cards — refused under
// a key the page has words for; c9's refusal carries no key — said as it came. c5 is in none: the answer says nothing of it.
const ADMITS = [
  { cellId: "c7", may: true, error: null, key: null, params: null, cardFit: null },
  { cellId: "c8", may: false, error: "c8 runs on GPU 0, 1, the group holds GPU 1",
    key: "onDemandJoinCard", params: { cell: "c8", runs: "GPU 0, 1", holds: "GPU 1" }, cardFit: null },
  { cellId: "c9", may: false, error: "c9 is an assembly of india, the group is on hotel", key: null, params: null, cardFit: null },
];
const groupsOf = (shown, now = NOW) => OnDemand.of(answer(shown), now).forHost("hotel");
const listOf = (shown, over = {}) => new OnDemandList({ groups: groupsOf(shown), said: { answer: answer(shown) }, node: NODE, admin: true, ...over });
const membersOf = (shown, now = NOW) => { const g = groupsOf(shown, now)[0]; return g.cells.map((c) => new OnDemandMember(g, c)); };
const said = (shown, id, now = NOW) => { const m = membersOf(shown, now).find((one) => one.id === id); return [m.state, m.words]; };
// The list's own rows, as machine-head.js MachineRack hands them: c1 holds memory (its row in Running), c9 the machine does not list.
const rowOf = (id) => (id === "c1" ? { name: "Flash-Basalt", figure: "71.9 GB", owner: "c1", series: 1, t: "machine-map-legend", tId: "c1",
                                       pick: 'data-machine-pick="c1" data-t="machine-map-legend" data-t-id="c1"' }
  : id === "c9" ? null : { name: `row ${id}`, figure: "", owner: id, idle: true, t: "on-demand-list-row", tId: id,
                           pick: `data-machine-pick="${id}" data-t="on-demand-list-row" data-t-id="${id}"` });
const cardOf = (index) => `GPU ${index} · ${Number(index) === 1 ? "RTX 5090" : "RTX 3090"}`;
const buildOf = (id) => ({ name: `row ${id}`, quant: "" });
const itemsOf = (list) => list.items({ rowOf, cardOf, buildOf });
// One page's clock on a stand: its timeouts are driven by a pin and its controls report their open or held state.
const clockDoc = () => {
  const doc = { names: [], tasks: [], menu: false, panel: false, drag: false,
    documentElement: { classList: { contains: (cls) => cls === "machine-dragging" && doc.drag } },
    querySelector: (sel) => (doc.menu && sel.includes('.ui-menu-list:not([hidden])')) || (doc.panel && sel.includes(".on-demand-list-panel")) ? {} : null,
    querySelectorAll: (sel) => sel === '[data-od-list-mode="cycle"]' ? doc.names.filter((el) => el.dataset.odListMode === "cycle") : [],
    defaultView: { setTimeout: (fn, delay) => doc.tasks.push({ fn, delay }) },
  };
  return doc;
};
// The words, state and hover are written in place. The parent row reports pointer and keyboard interaction.
const lineEl = (words = "", over = {}, doc = clockDoc()) => { const span = { textContent: words, className: "", removeAttribute: (name) => { delete span[name]; } }; const attrs = {};
  const el = { span, dataset: { odListWhy: "g1a2b3c4d|c2", tState: "", odListMode: "cycle", odListPhase: "name", ...over },
    hover: false, focus: false, ownerDocument: doc,
    closest: (sel) => sel === ".ui-legend-row" ? { matches: (s) => (el.hover && s.includes(":hover")) || (el.focus && s.includes(":focus-visible")) } : null,
    querySelector: (sel) => (sel === "[data-od-list-words]" ? span : null),
    getAttribute: (name) => (name in attrs ? attrs[name] : null), setAttribute: (name, value) => { attrs[name] = String(value); },
    removeAttribute: (name) => { delete attrs[name]; }, attrs };
  doc.names.push(el);
  return el;
};
// A view of the page with every way out recorded: what it wrote, asked, read again and drew again.
const viewOf = ({ admin = true, fail = null, ask = true, shown = [group()], said = { ok: true } } = {}) => {
  const log = { writes: [], asks: [], opts: [], refreshes: 0, rereads: 0, redraws: 0, gate: null };
  const view = new OnDemandView({ doc: { addEventListener: () => {}, querySelectorAll: () => [] }, read: () => ({ answer: answer(shown) }),
    admin: () => admin, node: () => NODE,
    write: async (path, body) => { log.writes.push([path, body]); if (log.gate) await log.gate; if (fail) throw fail; return said; },
    ask: async (words, opts) => { log.asks.push(words); if (opts) log.opts.push(opts); return ask; }, refresh: async () => { log.refreshes += 1; },
    reread: async () => { log.rereads += 1; }, redraw: () => { log.redraws += 1; } });
  return { view, log };
};
// An element under the pointer, by the marks of what it lies in: `closest("[data-od-drop-out]")` finds one marked `odDropOut`, and so on.
const under = (marks) => ({ closest: (sel) => { const name = (sel.match(/^\[data-([a-z-]+)\]$/) || [])[1];
  const key = name ? name.replace(/-([a-z])/g, (_, c) => c.toUpperCase()) : "";
  return key && key in marks ? { dataset: marks } : null; } });
const pressOn = (data) => ({ target: { closest: (sel) => (sel === "[data-od-list-press]" ? { dataset: data } : null) } });
const ID = "g1a2b3c4d";
const heldBy = [{ cellId: "c7", name: "Outside", cards: [1] }];
const pressGroup = (action, cellId = "") => pressOn({ odListPress: action, odListGroup: ID, odListCell: cellId, odListOn: "true" });
const groupHtml = list => itemsOf(list).filter(item => item.itemCls?.endsWith("--top") || item.itemCls?.endsWith("--end")).map(item => item.html).join("");
const headOf = (list) => itemsOf(list).find((item) => item.itemCls?.endsWith("--top"));
// What the «⋯» of the first group holds, top to bottom: the role, the words and the press of every element in it, and whether it is shut; null — no menu.
const menuOf = (list) => {
  const inside = headOf(list).html.match(/<div class="ui-menu-list"[^>]*>(.*?)<\/div><\/div>/)?.[1];
  return inside === undefined ? null : [...inside.matchAll(/<\w+([^>]*)>([^<]*)/g)].map(([, attrs, words]) =>
    [attrs.match(/ role="(\w+)"/)?.[1] ?? "", strip(words), attrs.match(/ data-od-list-press="([\w-]+)"/)?.[1] ?? "", / disabled$/.test(attrs)]);
};
const heldError = () => Object.assign(new Error("controller's refusal"), {
  data: { key: "onDemandCardsHeld", params: { group: ID, held: "GPU 1: c7 «Outside»" } }
});
// What the list says of a group's switch: the «!» beside it as [what is seen, its name, its hint], null for none; the switch's own state and hint;
// whether a reader of the section sees `words`; and whether it draws a way out of the refusal, which only Routing does (#754).
const switchOf = (list, words = "") => {
  const html = groupHtml(list);
  const tag = (name) => html.match(new RegExp('<[a-z]+ [^>]*data-t="' + name + '"[^>]*>[^<]*'))?.[0];
  const attr = (el, name) => strip(el?.match(new RegExp(" " + name + '="([^"]*)"'))?.[1] ?? "");
  const mark = tag("on-demand-list-switch-refused"), toggle = tag("on-demand-list-switch");
  return { mark: mark ? [strip(mark), attr(mark, "aria-label"), attr(mark, "title")] : null, on: attr(toggle, "aria-checked"), hint: attr(toggle, "title"),
           seen: !!words && strip(html).includes(words), ways: /(take|stop)-and-switch/.test(html) };
};
// One group and what the controller answers to each press of its switch, in turn: an error refuses, anything else is where the group stands then.
const switchStand = (over, ...answers) => {
  const shown = [group(over)];
  const { view, log } = viewOf({ shown });
  view.write = async (path, body) => { log.writes.push([path, body]); const said = answers.shift(); if (said instanceof Error) throw said; shown[0].on = said; return { ok: true }; };
  return { shown, view, log, look: (words) => switchOf(view.list(NODE), words), press: () => view.switchGroup(ID) };
};
const HELD = () => I.t("onDemandCardsHeld", { group: ID, held: "GPU 1: c7 «Outside»" });
const outQuestion = async (v) => {
  v.view.drop.take("c1", {group:"holds"});
  const pending = v.view.drop.drop({groupId:"g1a2b3c4d",way:"out"});
  v.view.drop.end();
  await pending;
  return v.log.asks[0];
};
// One drag as the page makes it: taken, let go over the place, over at once (`end`); the request goes on after it.
const dragTo = (view, cellId, way, { groupId = ID, facts = { group: "bench" } } = {}) => {
  view.drop.take(cellId, facts);
  const sent = view.drop.drop({ groupId, way });
  view.drop.end();
  return sent;
};
const settle = () => new Promise((done) => setImmediate(done));
// What the controller says of those that wait to join a group and of those it did not take (`joining`, issue #763), and what the list draws of them.
const join = (id, state, over = {}) => ({ cellId: id, name: "n-" + id, state, switchOn: false, checking: null, why: null, refused: null, ...over });
const howFar = (gib) => ({ file: "sierra/old/Old-Q8.gguf", shelf: "model cache", doneBytes: gib * 2 ** 30, bytes: 9 * 2 ** 30 });
const joinItems = (joining, over = {}) => itemsOf(listOf([group({ joining })], over)).filter((item) => item.key.startsWith("od-join"));
const reset = () => { st.ui.latestOnDemand = undefined; st.ui.accountRole = "admin"; };
"""

# The English words of the switch (static/js/i18n/en.js): what it does, off and on, and why the controller refuses a card another assembly holds.
SHARED = "GPU 1 is shared. Switching the group on reserves it for the group."
RESERVED = "GPU 1 is reserved for this group's assemblies. Switching off lets them finish their replies and stops them."
HELD = "Group g1a2b3c4d cannot take the card. An assembly outside the group holds it (GPU 1: c7 «Outside»)."

PINS = [
    ("lost_ordinary_response", '',
     r'''await (async () => {
        const check = async (way, cellId) => {
          const {view,log} = viewOf({shown:[group({admits:ADMITS})], fail:new TypeError("offline")});
          view.drop.take(cellId, {group:"bench"});
          await view.drop.drop({groupId:ID,way});
          return [log.writes,log.refreshes,log.rereads,view.drop.refusal?.words === I.t("buildMoveUnknown")];
        };
        return [await check("in","c7"),await check("out","c3")];
     })()''',
     '''[[[["/api/on-demand/group/add",{"groupId":"g1a2b3c4d","cellId":"c7"}]],1,1,true],
         [[["/api/on-demand/group/remove",{"groupId":"g1a2b3c4d","cellId":"c3"}]],1,1,true]]''',
     "#733: потеря ответа при добавлении и выводе без успешного чтения не означает отказ и не повторяет запись"),

    ("return_from_confirmation", '',
     '''(() => {
        const focused = [];
        const toggle = { dataset: { tId: "g1" }, focus: () => focused.push("g1") };
        const doc = { body: {}, querySelectorAll: () => [toggle] };
        const view = new OnDemandView({ doc });
        for (const active of [doc.body, { closest: (q) => q === "#confirmOverlay[hidden]" }, { closest: () => null }]) {
          doc.activeElement = active;
          view.focusList("g1", "on-demand-list-switch");
        }
        return focused;
      })()''',
     '''["g1","g1"]''',
     "после закрытия подтверждения фокус возвращается на переключатель группы, но не уходит из другого поля"),

    ("states_and_order", '',
     '''(() => { const lane = { ...LANE, state: "starting", next: "c6" };
        const cells = [cell("c3", "Mini", { lastRun: MEASURED(8) }), cell("c4", "Old", { gone: "no such assembly" }),
          cell("c2", "Strata", { queue: { waiting: 2, running: 0, waitingSince: 980 }, waits: { reason: "free", card: 1 } }),
          cell("c5", "Broken", { mark: "failed" }), cell("c1", "Basalt", { mark: "open" }), cell("c6", "Next"),
          cell("c7", "Refused", { waits: { reason: "failed", error: "out of memory" } })];
        const list = listOf([group({ lane, cells })]);
        const order = list.ordered(list.groups[0]).map(({ member: m }) => [m.id, m.state]);
        const draining = membersOf([group({
          lane: { ...LANE, state: "draining", next: "c2", holders: [...LANE.holders, { cellId: "c4", since: 870 }] },
          cells: [
            cell("c1", "Basalt", { waits: { reason: "leaving", card: 1, next: "c2" } }),
            cell("c2", "Strata", { waits: { reason: "draining", card: 1, holder: "c1", why: "no-room" } }),
            cell("c4", "Other resident"), cell("c3", "Mini"),
          ],
        })]).map((m) => [m.id, m.state]);
        return { order, draining }; })()''',
     '''{"order": [["c1", "card"], ["c6", "coming"], ["c2", "waiting"], ["c5", "failed"], ["c7", "failed"], ["c3", "stand"], ["c4", "gone"]],
        "draining": [["c1", "leaving"], ["c2", "coming"], ["c4", "card"], ["c3", "stand"]]}''',
     "в разделе группы — на карте, потом встающая на карту, ждущая, не стартующая (по метке и по причине запросов), стоящая и в конце "
     "пропавшая из флота; держащая карту в смене — «уступает карту», та, к которой идёт карта, — «встаёт на карту»; negative: порядок "
     "ответа контроллера (c3 первой) не держится. Вторая сборка на карте продолжает работать, пока первая уступает место"),

    ("a_silent_machine", '',
     '''await (async () => { const silent = { mark: "silent", goes: { card: null, reason: "silent" }, waits: { reason: "silent", machine: "sabre", since: 600 } }, run = (state) => ({ run: { state, card: 1 } });
        const cells = [cell("c3", "Mini", { ...silent, ...run("stopped") }), cell("c4", "Old", { gone: "no such assembly" }), cell("c1", "Basalt", { ...silent, ...run("running") }),
          cell("c6", "Next", { ...silent, ...run("starting") }), cell("c2", "Strata", { ...silent, queue: { waiting: 2, running: 0, waitingSince: 980 } })];
        const list = listOf([group({ cells })]), rows = () => list.ordered(list.groups[0]).map(({ member: m }) => [m.id, m.state, m.words]);
        const one = list.ordered(list.groups[0])[0].member, en = rows(); await I.setLang("ru");
        try { return { en, ru: rows()[0], hover: one.title, look: [OnDemandList.wordsClass(one), one.nameMode()] }; } finally { await I.setLang("en"); } })()''',
     '''{"en": [["c3", "silent", "machine silent"], ["c1", "silent", "machine silent"], ["c6", "silent", "machine silent"], ["c2", "silent", "machine silent"], ["c4", "gone", "gone from the fleet"]],
        "ru": ["c3", "silent", "машина молчит"], "hover": "машина sabre молчит с 00:10: запросы к её моделям сразу получают отказ",
        "look": ["on-demand-list-why--wait", "cycle"]}''',
     "машина молчит (#761): прошлый отчёт говорил «на карте» и «встаёт», но сейчас этого никто не знает — у всех сборок группы одно слово, а подсказка называет машину и с какого часа она молчит. "
     "negative: пропавшая из флота остаётся пропавшей"),

    ("the_last_to_stop_stands_highest", '',
     '''(() => { const cells = [cell("c3", "Never"), cell("c2", "Early"), cell("c9", "Gone", { gone: "no such assembly" }), cell("c6", "Nobody knows"), cell("c1", "Basalt", { mark: "open" }), cell("c8", "Never too"),
          cell("c5", "In a silence"), cell("c4", "Late"), cell("c7", "Asked", { queue: { waiting: 2, running: 0, waitingSince: 980 } })];
        const stops = { c2: { state: "known", at: 500, from: 400 }, c3: { state: "never" }, c4: { state: "known", at: 900 }, c5: { state: "unknown", heard: 700 }, c6: { state: "unknown" }, c7: { state: "known", at: 100 }, c8: { state: "never" } };
        const list = listOf([group({ cells })]), of = (rowOf) => list.ordered(list.groups[0], rowOf).map(({ member }) => member.id).join(" ");
        return [of((id) => (id === "c1" ? {} : { last: new LastStop(stops[id]) })), of(() => null)]; })()''',
     '''["c1 c7 c4 c5 c2 c6 c3 c8 c9", "c1 c7 c3 c2 c6 c8 c5 c4 c9"]''',
     "#737: среди остановленных чем позже остановилась, тем выше; остановилась при молчании машины — по последнему отчёту; когда — никто не знает — ниже; не работавшие ни разу — внизу, "
     "в порядке контроллера. negative: порядок состояний прежний (ждущая выше остановленных, пропавшая последняя), и без строк машины порядок контроллера держится"),

    ("a_silence_moves_no_row", '',
     '''(() => { const did = { c1: "running", c2: "ready", c3: "starting", c4: "stopped", c5: "failed", c6: "stopped", c7: "leaving" };
        const phases = { running: "running", ready: "running", starting: "warming", stopped: "stopped", failed: "error", leaving: "stopping" };
        const at = { c4: 500, c5: 600, c6: 700 }, ids = ["c4", "c3", "c6", "c1", "c5", "c7", "c2"];
        const rowOf = (id) => ({ heard: phases[did[id]], last: new LastStop(at[id] ? { state: "known", at: at[id] } : { state: "never" }) });
        const of = (over, rows = rowOf) => { const list = listOf([group({ cells: ids.map((id) => cell(id, id, over(id))) })]); return list.ordered(list.groups[0], rows).map(({ member }) => member.id).join(" "); };
        const said = (id) => ({ run: { state: did[id], card: 1 } }), silent = { waits: { reason: "silent", machine: "sabre", since: 600 }, mark: "silent" };
        return [of(said), of((id) => ({ ...said(id), ...silent })), of(() => ({ run: { state: "unknown", card: null }, ...silent })), of(() => ({ run: { state: "unknown", card: null } })), of(() => ({ ...silent }), () => null)]; })()''',
     '''["c1 c2 c7 c3 c6 c5 c4", "c1 c2 c7 c3 c6 c5 c4", "c1 c2 c7 c3 c6 c5 c4", "c1 c2 c7 c3 c6 c5 c4", "c4 c3 c6 c1 c5 c7 c2"]''',
     "#737: машина замолчала — порядок строк тот же, что по её последнему отчёту: работающие, уходящая, встающая, остановленные по времени; так же и пока о процессах группы ещё никто не сказал. "
     "negative: машина не говорила о сборках ничего — порядок контроллера"),

    ("a_silence_keeps_the_places_of_before", '',
     '''(() => { const places = new OnDemandPlaces(), row = (at, heard) => ({ heard, last: new LastStop({ state: "known", at }) });
        const rows = { c1: row(400, "running"), c2: row(500, "stopped"), c3: row(700, "stopped"), c4: row(600, "stopped") };
        const of = (over, more = { places }) => { const list = listOf([group({ lane: { state: "steady", holders: [{ cellId: "c1", since: 960 }], next: null, since: null }, cells: Object.keys(rows).map((id) => cell(id, id, over(id))) })], more);
          return list.ordered(list.groups[0], (id) => rows[id]).map(({ member }) => member.id).join(" "); };
        const waits = (id) => ({ c1: { mark: "open", card: 0 }, c2: { waits: { reason: "no-room", card: 0 } }, c4: { queue: { waiting: 2, waitingSince: 900, running: 0 } } })[id] || {};
        const silent = () => ({ waits: { reason: "silent", machine: "sabre", since: 600 }, mark: "silent" });
        return [of(waits), of(silent), of(silent), of(silent, {}), of(waits), of(() => ({})), of(silent)]; })()''',
     '''["c1 c2 c4 c3", "c1 c2 c4 c3", "c1 c2 c4 c3", "c1 c3 c4 c2", "c1 c2 c4 c3", "c1 c3 c4 c2", "c1 c3 c4 c2"]''',
     "#737: машина замолчала — ждавшая места и ждавшая очереди стоят там же, где стояли: ответ контроллера о них больше не говорит, место помнит страница; связь вернулась — порядок снова по делам. "
     "negative: страница, открытая при молчании, ставит их по последнему отчёту; что ждало раньше и до молчания перестало, места не держит"),

    ("the_head_holds_the_strip", '',
     '''(() => { const seen = [], light = { cell: "c1" }; let minute = 1;
        const strips = { light, strip: (node, group, buildOf) => { seen.push([node.id, group.id, buildOf("c1")]); return { html: (lit) => `<STRIP ${minute} ${lit.cell}>`, write: (el, lit) => { el.wrote = [minute, lit.cell]; } }; } };
        const of = (over = {}) => itemsOf(listOf([group()], { strips, ...over }))[0], first = of(); minute = 2; const second = of(), none = of({ strips: null }), wide = of({ panels: new Set([ID]) }), open = of({ openMenu: ID });
        const el = { found: "", querySelector: (sel) => { el.found = sel; return el.part = {}; } }; second.live.write(el);
        const at = (html) => ["on-demand-list-line", "<STRIP", "on-demand-list-panel"].map((part) => html.indexOf(part)).filter((i) => i >= 0);
        return { seen: seen[0], where: at(wide.html).every((i, n, all) => !n || all[n - 1] < i), one: [first.key === second.key, first.html === second.html, RackLegend.sumOf(first) === RackLegend.sumOf(second)], alike: second.html.replace("<STRIP 2 c1>", "") === none.html,
          open: [open.key === second.key, open.html === second.html, RackLegend.sumOf(open) === RackLegend.sumOf(second)],
          wrote: [el.found, el.part.wrote], none: "live" in none, broken: "live" in of({ groups: groupsOf([{ id: "gX", hostId: "hotel", unreadable: "does not read" }]) }) }; })()''',
     '''{"seen": ["hotel", "g1a2b3c4d", {"name": "row c1", "quant": ""}], "where": true, "one": [true, false, true], "alike": true, "open": [true, false, true], "wrote": [".run-strip", [2, "c1"]], "none": false, "broken": false}''',
     "#737: полоса стоит в заголовке группы под именем карты и над цифрами; её движение и открытое меню не делают заголовок другим — новое пишется на место, и меню живёт; "
     "negative: без полос заголовок прежний, у нечитаемой группы полосы нет"),

    ("words_en", '',
     '''(() => { const words = (shown, id, now) => said(shown, id, now)[1];
        const stale = group({ lane: { ...LANE, state: "starting", next: "c3" },
                             cells: [cell("c3", "Mini", { lastRun: { state: "stale", healthSeconds: 43, at: 800 } })] });
        const never = group({ lane: { ...LANE, state: "starting", next: "c3" }, cells: [cell("c3", "Mini")] });
        const quiet = group({ lane: { ...LANE, state: "no-proxy" } });
        const off = group({ on: false });
        const noCount = group({ cells: [cell("c2", "Strata", { queue: null, waits: { reason: "behind", first: "c1" } })] });
        const failed = group({ cells: [cell("c5", "B", { waits: { reason: "failed", error: "out of memory" } }), cell("c6", "C", { mark: "failed" })] });
        const coming = group({ lane: { ...LANE, state: "starting", next: "c3" } });
        const leaving = group({ lane: { ...LANE, state: "draining", next: "c2" },
          cells: [cell("c1", "Basalt", { waits: { reason: "leaving", card: 1, next: "c2" } })] });
        return { card: words([group()], "c1"), noClock: words([group()], "c1", null), waiting: words([group()], "c2"), stand: words([group()], "c3"),
          stale: words([stale], "c3"), never: words([never], "c3"), quiet: words([quiet], "c3"), off: [words([off], "c3"), words([off], "c1")],
          noCount: words([noCount], "c2"), failed: [words([failed], "c5"), words([failed], "c6")], gone: words([group({ cells: [cell("c4", "Old", { gone: "deleted" })] })], "c4"),
          coming: words([coming], "c3"), leaving: words([leaving], "c1") }; })()''',
     '''{"card": "on the card", "noClock": "on the card", "waiting": "waits its turn · 1 request, 14\u00a0s",
        "stand": "", "stale": "coming onto the card · start ≈43\u00a0s before its changes", "never": "coming onto the card · start: not measured",
        "quiet": "", "off": ["", "on the card"], "noCount": "waits its turn",
        "failed": ["will not start: out of memory", "will not start: nothing said why"], "gone": "gone from the fleet",
        "coming": "coming onto the card · start ≈8\u00a0s", "leaving": "giving the card up · finishing its answers"}''',
     "состояние показывает, что сборка на карте, очередь или время старта при запуске. У стоящей сборки слов состояния нет при любом состоянии группы."),

    ("words_ru", '',
     '''await (async () => { await I.setLang("ru");
        try { return membersOf([group()]).map((m) => m.words); } finally { await I.setLang("en"); } })()''',
     '''["на карте", "ждёт очереди · 1 запрос, 14\u00a0с", ""]''',
     "по-русски строки говорят о сборке на карте и об очереди. У стоящей сборки строки нет"),

    ("title_is_the_controllers_reason", '',
     '''(() => { const [c1, c2, c3] = membersOf([group()]); const gone = membersOf([group({ cells: [cell("c4", "Old", { gone: "deleted on 1 Dec" })] })])[0];
        return [c1.title, c2.title, c3.title, gone.title]; })()''',
     '''["", "there is room on the card: a start takes ≈43\u00a0s", "", "deleted on 1 Dec"]''',
     "подсказка строки — причина контроллера целой фразой (место есть и сколько займёт старт) и почему сборки нет во флоте; negative: где "
     "контроллер ничего не сказал, подсказки нет, а не выдуманная"),

    ("no_room_cycles_in_the_name", '',
     '''(() => {
        const waiting = cell("c2", "Strata", {
          waits: { reason: "no-room", card: 0 }, queue: { waiting: 1, waitingSince: 986, running: 0, lastDoneAt: null },
        });
        const shown = group({ cells: [waiting] });
        const list = listOf([shown]);
        const { member } = list.ordered(list.groups[0])[0];
        const row = itemsOf(list)[1];
        const el = lineEl();
        OnDemandList.paint(el, member);
        const painted = [el.dataset.tState, el.dataset.odListMode, el.span.className, el.span.textContent, el.attrs.title];
        const draining = group({ cells: [
          group().cells[0], { ...waiting, waits: { reason: "draining", why: "no-room", holder: "c1", card: 1 } },
        ], lane: { ...LANE, state: "draining", next: "c2" } });
        const incoming = membersOf([draining])[1];
        return { painted, inline: row.nameHtml.includes('data-od-list-mode="cycle"'), under: !!row.under,
          incoming: [incoming.state, incoming.title] };
     })()''',
     '''{"painted": ["noroom", "cycle", "on-demand-list-why--noroom", "no room", "waits: no room left on GPU 0"],
        "inline": true, "under": false,
        "incoming": ["coming", "the cards are being given up: Flash-Basalt finishes its answers · waits: no room left on GPU 1"]}''',
     "нехватка места меняет цвет и текст в строке имени. Карта 0 видна в подсказке. Когда место освобождают, подсказка называет и причину, и сборку"),

    ("one_too_large_at_work_waits_its_turn", '',
     '''(() => { const waits = { reason: "at-work", card: 1, lacks: [{ of: "card", needMiB: 16882, leftMiB: 16706 }], beside: ["c1"] }, queue = { waiting: 1, waitingSince: 986, running: 0, lastDoneAt: null };
        const row = (over) => { const [, m] = membersOf([group({ cells: [group().cells[0], cell("c2", "Strata", { waits, queue, ...over })] })]); return [m.state, m.words, m.look]; };
        const [, one] = membersOf([group({ cells: [group().cells[0], cell("c2", "Strata", { waits, queue })] })]);
        return { asked: row({}), with_its_run: row({ run: { state: "stopped", card: null } }), hover: one.title }; })()''',
     '''{"asked": ["waiting", "waits its turn · 1 request, 14\u00a0s", "wait"], "with_its_run": ["waiting", "waits its turn · 1 request, 14\u00a0s", "wait"],
        "hover": "waits its turn: at work it needs 16.5\u00a0GiB on GPU 1, beside Flash-Basalt there would be 16.3"}''',
     "#761: модели мешает только память в работе. Строка говорит «ждёт очереди», а не «нет места», подсказка называет числа и соседку"),

    ("members_and_free_cards", '',
     '''(() => { const withGone = group({ cells: [...group().cells, cell("c4", "Old", { gone: "deleted" })] });
        const second = { ...group({ cells: [] }), id: "g0", cards: [0] };
        const lone = new OnDemandList({ groups: [], said: { answer: answer([]) }, node: { id: "india", gpus: [{ index: 0 }, { index: 3 }, {}] } });
        return { members: [...listOf([withGone]).members()].sort(), free: listOf([group()]).freeCards(), none: listOf([group(), second]).freeCards(),
          lone: lone.freeCards() }; })()''',
     '''{"members": ["c1", "c2", "c3"], "free": ["0"], "none": [], "lone": ["0", "3"]}''',
     "из своих разделов списка уходят сборки групп, которые флот ещё знает; карты без группы — карты машины минус карты её групп, и GPU 0 "
     "тоже карта; negative: пропавшая из флота сборка ничего не уводит; карта без номера — не карта"),

    ("items_read", '',
     '''(() => { const items = itemsOf(listOf([group()]));
        const head = items[0]; const add = items.find((i) => i.key === "od-add:0");
        return { keys: items.map(keyOf), classes: items.map((i) => i.itemCls), marks: items.slice(0, 4).map((i) => i.itemAttrs),
          cap: strip((head.html.match(/<span class="on-demand-list-cap"[^>]*>.*?<\\/span>/) || [""])[0]), menu: head.html.includes('data-t="on-demand-list-menu" data-t-id="g1a2b3c4d"'),
          press: (head.html.match(/data-od-list-press="[\\w-]+"/g) || []).length, rows: items.slice(1, 4).map((i) => [i.t, i.tId, i.figure, !!i.pick]),
          under: items.slice(1, 4).map((i) => !!i.under),
          inline: items.slice(1, 4).map((i) => {
            const name = RackLegend.item(i).match(/<strong class="ui-legend-name">(.+?)<\\/strong>/)?.[1];
            return [name?.match(/data-t-state="(\\w+)"/)?.[1], strip(name)];
          }),
          regular: RackLegend.row(rowOf("c1")).includes('<strong class="ui-legend-name">Flash-Basalt</strong>'),
          drop: items.some((i) => i.key.startsWith("od-drop:")),
          add: [strip(add.html), add.html.includes('data-od-list-host="hotel" data-od-list-card="0" data-t="on-demand-list-add" data-t-id="0"')] }; })()''',
     '''{"keys": ["od:g1a2b3c4d:5:10", "od:g1a2b3c4d:c1:run", "od:g1a2b3c4d:c2:stand", "od:g1a2b3c4d:c3:stand",
                 "od-end:g1a2b3c4d:kept", "od-add:0"],
        "classes": ["on-demand-list-item on-demand-list-item--top", "on-demand-list-item on-demand-list-item--in", "on-demand-list-item on-demand-list-item--in",
                    "on-demand-list-item on-demand-list-item--in", "on-demand-list-item on-demand-list-item--end",
                    "on-demand-list-item on-demand-list-item--add"],
        "marks": ["data-od-list-group=\\"g1a2b3c4d\\"", "data-od-list-group=\\"g1a2b3c4d\\"", "data-od-list-group=\\"g1a2b3c4d\\"", "data-od-list-group=\\"g1a2b3c4d\\""],
        "cap": "GPU 1 · RTX 5090", "menu": true, "press": 3,
        "rows": [["machine-map-legend", "c1", "71.9 GB", true], ["on-demand-list-row", "c2", "", true], ["on-demand-list-row", "c3", "", true]],
        "under": [false, false, false],
        "inline": [["card", "Flash-Basalt on the card"], ["waiting", "row c2 waits its turn · 1 request, 14 s"], ["stand", "row c3"]],
        "regular": true,
        "drop": false,
        "add": ["On-demand group on GPU 0 · RTX 3090", true]}''',
     "раздел группы содержит голову с картой и изменением настроек, строки сборок и конец раздела. Состояние находится в имени сборки, "
     "у обычной строки имя прежнее. Без перетаскивания подсказки нет"),

    ("items_viewer_and_reading", '',
     '''(() => { const viewer = itemsOf(listOf([group()], { admin: false }));
        const reading = itemsOf(new OnDemandList({ groups: [], said: null, node: NODE, admin: true }));
        const silent = [{ error: "The caravan did not answer (502)" }, {}].flatMap((why) => itemsOf(new OnDemandList({ groups: [], said: { answer: null, ...why }, node: NODE, admin: true })));
        const noCards = itemsOf(new OnDemandList({ groups: [], said: null, node: { id: "x", gpus: [] }, admin: true }));
        const none = itemsOf(new OnDemandList({ groups: [], said: { answer: answer([]) }, node: NODE, admin: true }));
        return { viewer: [viewer.map(keyOf), viewer.some((i) => String(i.html || "").includes("data-od-list-press"))],
          reading: reading.map((i) => [i.key, strip(i.html)]), silent: silent.map((i) => [i.key, strip(i.html)]), noCards, none: none.map((i) => i.key) }; })()''',
     '''{"viewer": [["od:g1a2b3c4d:5:10", "od:g1a2b3c4d:c1:run", "od:g1a2b3c4d:c2:stand", "od:g1a2b3c4d:c3:stand", "od-end:g1a2b3c4d:kept"], false],
        "reading": [["od-note:reading", "Reading the groups…"]], "silent": [["od-note:silent", "The caravan did not answer (502)"], ["od-note:silent", "The caravan did not answer"]],
        "noCards": [], "none": ["od-add:0", "od-add:1", "od-add:0,1"]}''',
     "зритель видит тот же раздел без единого нажатия и без кнопок новой группы; пока группы не прочитаны — строка «читаю», контроллер не "
     "отвечает — его слова; negative: ни то ни другое не рисуется машиной без групп; машине без карт без чтения нечего сказать; прочитанная "
     "машина без групп — по нажатию на каждую карту"),

    ("items_empty_gone_unlisted", '',
     '''(() => { const empty = itemsOf(listOf([group({ cells: [] })])); const emptyOff = itemsOf(listOf([group({ cells: [], on: false })]));
        const emptyViewer = itemsOf(listOf([group({ cells: [] })], { admin: false }));
        const odd = group({ cells: [cell("c9", "Unlisted"), cell("c4", "", { gone: "deleted" })] });
        const admin = itemsOf(listOf([odd])); const viewer = itemsOf(listOf([odd], { admin: false }));
        return { empty: [empty.map(keyOf), strip(empty[1].html)], emptyOff: strip(emptyOff[1].html),
          emptyViewer: [emptyViewer.map(keyOf), strip(emptyViewer[1].html)],
          odd: admin.slice(1, 3).map((i) => [i.key, i.name, !!i.pick, i.attrs, !!i.under?.includes('data-t="on-demand-list-leave" data-t-id="c4"')]),
          gone: [admin[2].nameHtml ?? null, admin[2].under.includes('data-t-state="gone" title="deleted"'), strip(admin[2].under)],
          leave: admin[2].under.includes('data-od-leave="c4" data-od-group="g1a2b3c4d"'), viewerLeave: viewer[2].under.includes("data-od-leave") }; })()''',
     '''{"empty": [["od:g1a2b3c4d:5:10", "od-end:g1a2b3c4d:empty", "od-add:0"], "No assembly in it yet"],
        "emptyOff": "No assembly in it yet",
        "emptyViewer": [["od:g1a2b3c4d:5:10", "od-end:g1a2b3c4d:empty"], "No assembly in it yet"],
        "odd": [["od:g1a2b3c4d:c9:unlisted", "Unlisted", false, "data-t=\\"on-demand-list-row\\" data-t-id=\\"c9\\" data-t-state=\\"unlisted\\"", false],
                ["od:g1a2b3c4d:c4:gone", "c4", false, "data-t=\\"on-demand-list-row\\" data-t-id=\\"c4\\" data-t-state=\\"gone\\"", true]],
        "gone": [null, true, "gone from the fleet Out of the group"],
        "leave": true, "viewerLeave": false}''',
     "пустая группа сообщает, что сборок пока нет. Сборка, которой машина не называет, — строка её имени, ничего не выбирающая; "
     "пропавшая из флота — по номеру, с «Убрать из группы» у администратора; negative: у зрителя кнопки нет, а пустой группе не рисуется "
     "строка-призрак"),

    ("those_that_wait_to_join", '',
     '''(() => { const rows = [join("c7", "checking", { checking: howFar(2.25) }), join("c8", "looking", { switchOn: true }), join("c9", "silent", { why: "hotel does not report" }),
          join("c6", "coming"), join("c5", "refused", { refused: { error: "hotel: no room", key: "modelLibrarySilent", params: {} } })];
        const items = itemsOf(listOf([group({ joining: rows })], { nameOf: (id) => (id === "c7" ? "Page name" : "") }));
        const first = items.findIndex((item) => item.key.startsWith("od-join")), shown = items.filter((item) => item.key.startsWith("od-join"));
        return { rows: shown.map((item) => [item.key, strip(item.html)]), at: [first, items[first + shown.length].key], state: shown.map((item) => item.html.match(/data-t-state="(\\w+)"/)[1]),
          kind: [...new Set(shown.map((item) => [item.itemCls, item.itemAttrs].join(" ")))], hover: [...shown[1].html.matchAll(/ title="([^"]*)"/g)].map((one) => one[1]) }; })()''',
     json.dumps({"rows": [
         ["od-join:g1a2b3c4d:c7", "Page name Cancel Waits to join the group: the machine looks for room on its disk and compares old copies with the library. The assembly joins by itself."],
         ["od-join-copy:g1a2b3c4d:c7", "sierra/old/Old-Q8.gguf 2.3 GiB of 9 GiB"],
         ["od-join:g1a2b3c4d:c8", "n-c8 Cancel Waits to join the group: the machine looks for room on its disk and compares old copies with the library. The assembly joins by itself. "
                                  "Then the group switches on."],
         ["od-join-copy:g1a2b3c4d:c8", ""],
         ["od-join:g1a2b3c4d:c9", "n-c9 Cancel Waits to join the group: the machine does not answer. The caravan asks it again, and the assembly joins by itself."],
         ["od-join-copy:g1a2b3c4d:c9", ""],
         ["od-join:g1a2b3c4d:c6", "n-c6 Cancel Waits to join the group: the machine is still bringing the files of this assembly's former settings. The assembly joins by itself."],
         ["od-join-copy:g1a2b3c4d:c6", ""],
         ["od-join:g1a2b3c4d:c5", "n-c5 Close The assembly did not join the group: the model library did not answer the machine. The machine cannot tell whether it has room for the "
                                  "files of this assembly. Try again later."]],
         "at": [1, "od:g1a2b3c4d:c1:run"], "state": ["waits", "checking", "waits", "looking", "silent", "silent", "waits", "coming", "refused"],
         "kind": ['on-demand-list-item on-demand-list-item--in data-od-list-group="g1a2b3c4d"'], "hover": ["sierra/old/Old-Q8.gguf"]}),
     "#763: ждущая сборка стоит под головой группы, раньше её сборок: имя, как у неё в списке, чего она ждёт и что будет потом, ниже — какую копию машина сверяет и сколько "
     "сделано. Настройки сборки сменили, а файлы прежних ещё едут, — строка говорит и это. Не принятая группой стоит там же, со словами отказа. negative: пока машина "
     "ничего не сверяет, имени и чисел нет"),

    ("join_file_is_text", '''const checking = { ...howFar(1), file: 'Copy/"<b>&.gguf' };
        const html = joinItems([join("c7", "checking", { checking })])[1].html;''',
     '''html.includes('<bdi dir="ltr" title="Copy/&quot;&lt;b&gt;&amp;.gguf">Copy/&quot;&lt;b&gt;&amp;.gguf</bdi>')''',
     'true', "#772: the file being checked stays text in both the visible line and its hint"),

    ("the_figures_of_a_wait_leave_its_button_alone", '',
     '''(() => { const at = (checking) => joinItems([join("c7", checking ? "checking" : "looking", { checking })]).map((item) => item.html);
        const [one, two, none] = [at(howFar(2)), at(howFar(3)), at(null)];
        return { still: one[0] === two[0] && one[0] === none[0], moved: one[1] !== two[1], line: none.length }; })()''',
     '''{"still": true, "moved": true, "line": 2}''',
     "#763: с каждым опросом переписывается только строка файла. Имя, слова и кнопка остаются прежним элементом, и строка файла не пропадает между двумя копиями"),

    ("who_may_end_a_wait", '',
     '''(() => { const rows = [join("c7", "looking"), join("c5", "refused", { refused: { error: "why" } })];
        const buttons = (over) => joinItems(rows, over).flatMap((item) => item.html.match(/<button[^>]*>/g) || []).map((one) => [one.match(/aria-label="([^"]*)"/)[1],
          one.match(/data-od-list-press="([^"]*)" data-od-list-group="([^"]*)" data-od-list-cell="([^"]*)"/).slice(1).join(" "), one.includes(" disabled")]);
        return { admin: buttons({}), busy: buttons({ busy: new Set(["group:g1a2b3c4d"]) }).map((one) => one[2]), viewer: buttons({ admin: false }) }; })()''',
     '''{"admin": [["Cancel · n-c7", "end-join g1a2b3c4d c7", false], ["Close · n-c5", "end-join g1a2b3c4d c5", false]], "busy": [true, true], "viewer": []}''',
     "#763: «Отмена» и «Закрыть» есть у администратора и заперты, пока группа пишется. negative: зритель читает те же строки без кнопок"),

    ("a_wait_is_ended_by_one_press", '',
     '''await (async () => { const shown = [group({ joining: [join("c7", "looking")] })], one = viewOf({ shown });
        const late = Object.assign(new Error("in English"), { data: { error: "in English", key: "onDemandJoinedMeanwhile", params: { cell: "c7" } } });
        const two = viewOf({ shown, fail: late });
        for (const { view } of [one, two]) { view.click(pressOn({ odListPress: "end-join", odListGroup: ID, odListCell: "c7" })); await settle(); }
        const viewer = viewOf({ shown, admin: false }); viewer.view.click(pressOn({ odListPress: "end-join", odListGroup: ID, odListCell: "c7" })); await settle();
        return { writes: one.log.writes, asked: one.log.asks, read: one.log.refreshes, late: strip(headOf(two.view.list(NODE)).html).includes("The wait is over: assembly c7 is in the group already. Nothing was stopped."),
          viewer: viewer.log.writes }; })()''',
     '''{"writes": [["/api/on-demand/group/remove", {"groupId": "g1a2b3c4d", "cellId": "c7", "waiting": true}]], "asked": [], "read": 1, "late": true, "viewer": []}''',
     "#763: одно нажатие убирает строку ждущей: останавливать нечего, поэтому без вопроса. Сборка, которая успела войти, остаётся в группе, и страница говорит об этом. "
     "negative: нажатие зрителя ничего не посылает"),

    ("a_controller_of_before_names_nobody_who_waits", '',
     '''[joinItems(undefined), joinItems(null), joinItems([null, {}])]''', '''[[], [], []]''',
     "#763: прежний Караван о ждущих не говорит ничего: лишних строк нет"),

    ("panel_typed_busy_words", '',
     '''(() => { const shut = itemsOf(listOf([group()]))[0].html;
        const panel = itemsOf(listOf([group()], { panels: new Set(["g1a2b3c4d"]) }))[0].html;
        const typed = itemsOf(listOf([group()], { panels: new Set(["g1a2b3c4d"]), typed: new Map([["g1a2b3c4d", { sliceMinutes: "7" }]]) }))[0].html;
        const busy = itemsOf(listOf([group()], { panels: new Set(["g1a2b3c4d"]), busy: new Set(["group:g1a2b3c4d", "add:hotel|0"]) }));
        const words = itemsOf(listOf([group()], { words: new Map([["group:g1a2b3c4d", "The group was not deleted: <no>"], ["add:hotel|0", "The group was not made: x"],
                                                                 ["add:india|0", "another machine's"]]) }));
        const value = (html, name) => (html.match(new RegExp(`name="${name}" type="number" value="(\\\\d+)" min="(\\\\d+)" max="(\\\\d+)"`)) || []).slice(1);
        return { shut: shut.includes("on-demand-list-panel"), panel: [value(panel, "sliceMinutes"), value(panel, "waitSeconds"), panel.includes('data-od-list-form="g1a2b3c4d"')],
          typed: [value(typed, "sliceMinutes"), value(typed, "waitSeconds")],
          busy: [(busy[0].html.match(/ disabled>/g) || []).length, busy.find((i) => i.key === "od-add:0").html.includes("disabled")],
          words: [strip(words[0].html).includes("The group was not deleted: <no>"), words[0].html.includes('role="alert" data-t="on-demand-list-refused"'),
                  strip(words.find((i) => i.key === "od-add:0").html), words.some((i) => String(i.html || "").includes("another machine"))] }; })()''',
     '''{"shut": false, "panel": [["5", "1", "60"], ["10", "0", "120"], true], "typed": [["7", "1", "60"], ["10", "0", "120"]],
        "busy": [4, true], "words": [true, true, "On-demand group on GPU 0 · RTX 3090 The group was not made: x", false]}''',
     "панель фигур — только открытая, со значениями группы в диапазонах контроллера, набранное и не сохранённое стоит вместо них; пока нажатие "
     "на проводе — обе строки «⋯», переключатель и «Сохранить» закрыты, кнопка новой группы тоже; слова отказа — под головой и под кнопкой; negative: отказ "
     "для карты другой машины на этой странице не стоит"),

    ("paint_in_place", '',
     '''(() => { const [, c2] = membersOf([group()]);
        const el = lineEl("old words");
        const first = OnDemandList.paint(el, c2);
        const state = [el.span.textContent, el.dataset.tState, el.span.className, el.attrs.title, el.dataset.odListPhase];
        const again = OnDemandList.paint(el, c2);
        const later = [OnDemandList.paint(el, membersOf([group()], NOW + 5)[1]), el.span.textContent, el.dataset.odListPhase];
        const update = (over, now) => OnDemandList.paint(el, membersOf([group({ cells: [cell("c2", "Strata", over)] })], now)[0]);
        const failed = update({ waits: { reason: "failed", error: "out of memory" } }, NOW + 9);
        const error = [el.span.textContent, el.dataset.odListPhase, el.span.className, el.attrs.title];
        const stand = update({}, NOW + 5);
        return { first, state, again, later, failed, error, stand: [stand, el.span.textContent, el.dataset.odListPhase, "title" in el.attrs] }; })()''',
     '''{"first": true, "state": ["waits its turn · 1 request, 14\u00a0s", "waiting", "on-demand-list-why--wait",
                                  "there is room on the card: a start takes ≈43\u00a0s", "name"],
        "again": false, "later": [true, "waits its turn · 1 request, 19\u00a0s", "status"],
        "failed": true, "error": ["will not start: out of memory", "status", "on-demand-list-why--bad", "will not start: out of memory"],
        "stand": [true, "", "name", false]}''',
     "такты меняют состояние и подсказку на месте. Сбой виден в фазе имени, остановка показывает имя в фазе состояния и снимает прежнюю подсказку"),

    ("running_call_cycles_in_the_name", '',
     r'''(() => {
        const doc = clockDoc();
        const realNow = Date.now; const realDoc = globalThis.document;
        let now = 999000;
        Date.now = () => now; globalThis.document = doc;
        try {
          const row = (genTps, requestsProcessing) => {
            const call = CellCall.of({ genTps, requestsProcessing });
            return { ...rowOf("c1"), name: "a-very-long-model-name".repeat(10),
              call: { on: call.calling, words: call.words(), hint: call.batchHint } };
          };
          const groupRow = (base) => listOf([group()], { groups: groupsOf([group()], now / 1000) })
            .items({ rowOf: (id) => id === "c1" ? base : rowOf(id), cardOf })[1];
          const base = row(42, 2);
          const item = groupRow(base);
          const html = RackLegend.item(item);
          const name = html.match(/<strong class="ui-legend-name">(.+?)<\/strong>/)?.[1] || "";
          const words = (name.match(/data-od-list-words[^>]*>(.*?)<\/span>/)?.[1] || "");
          const el = lineEl(words, { odListWhy: "g1a2b3c4d|c1",
            odListCalling: name.includes('data-od-list-calling=""') ? "" : undefined }, doc);
          const span = el.span;
          const rackRow = { dataset: { t: "machine-map-legend" }, querySelector: (sel) => sel === "[data-od-list-why]" ? el : null };
          const root = { querySelectorAll: (sel) => sel === ".ui-legend-row" ? [rackRow] : [] };
          const live = (speed, count) => MachineHeadLive.fill(root, [], [groupRow(row(speed, count))]);
          OnDemandList.paint(el, membersOf([group()], now / 1000)[0]);
          const initial = [item.key, name.includes(base.name), html.includes("is-calling"), span.textContent, html.includes("ui-legend-call")];
          const normal = RackLegend.item(base).includes("ui-legend-call");
          now += 6000;
          doc.tasks.shift().fn();
          const phase = el.dataset.odListPhase;
          live(57, 3);
          OnDemandList.paint(el, membersOf([group()], now / 1000)[0]);
          const during = [el.span === span, span.textContent, el.dataset.odListPhase];
          live(57, 0);
          const ended = [span.textContent, el.dataset.odListPhase];
          live(18, 1);
          return { initial, normal, phase, during, ended, next: span.textContent };
        } finally { Date.now = realNow; globalThis.document = realDoc; }
     })()''',
     '''{"initial": ["od:g1a2b3c4d:c1:run", true, true, "2 requests · generating 42\u00a0t/s", false], "normal": true,
        "phase": "status", "during": [true, "3 requests · generating 57\u00a0t/s", "status"], "ended": ["on the card", "status"],
        "next": "1 request · generating 18\u00a0t/s"}''',
     "скорость и число запросов занимают слот слов внутри имени. Второй строки у сборки группы нет, у обычной сборки она есть. "
     "На такте часы показывают сводку, живое обновление пишет в тот же узел, а после запроса там снова состояние группы"),

    ("name_clock_and_pauses", '',
     r'''(() => {
        const doc = clockDoc(); const c1 = lineEl("", { odListWhy: "g1a2b3c4d|c1" }, doc); const c2 = lineEl("", {}, doc);
        const read = () => [c1.dataset.odListPhase, c2.dataset.odListPhase, doc.tasks[0]?.delay ?? null];
        const realNow = Date.now; const realDoc = globalThis.document; const start = 999000;
        let now = start;
        Date.now = () => now; globalThis.document = doc;
        try {
          const tick = (elapsed) => { now = start + elapsed; doc.tasks.shift().fn(); return read(); };
          const redraw = (elapsed) => {
            now = start + elapsed;
            const list = listOf([group()], { groups: groupsOf([group()], now / 1000) });
            const rows = itemsOf(list).slice(1, 3);
            return rows.map((row) => [row.key, row.nameHtml.match(/data-od-list-phase="(\w+)"/)[1]]);
          };
          const initial = redraw(0);
          const noRowTimers = doc.tasks.length === 1;
          c1.hover = true;
          const hover = tick(6000);
          c1.hover = false;
          const resumed = tick(6100);
          const redrawn = redraw(6100);
          doc.menu = true;
          const menu = tick(9000);
          doc.panel = true; doc.menu = false;
          const panel = tick(9100);
          doc.drag = true; doc.panel = false;
          const drag = tick(9200);
          const rebuilt = redraw(9200);
          doc.drag = false; c1.focus = true;
          const focus = tick(9300);
          c1.focus = false;
          const unheld = tick(9400);
          doc.names.length = 0;
          const left = tick(15000);
          return { initial, noRowTimers, hover, resumed, redrawn, menu, panel, drag, rebuilt, focus, unheld, left };
        } finally { Date.now = realNow; globalThis.document = realDoc; }
     })()''',
     '''{"initial": [["od:g1a2b3c4d:c1:run", "name"], ["od:g1a2b3c4d:c2:stand", "name"]], "noRowTimers": true,
        "hover": ["name", "status", 100], "resumed": ["status", "status", 2900],
        "redrawn": [["od:g1a2b3c4d:c1:run", "status"], ["od:g1a2b3c4d:c2:stand", "status"]],
        "menu": ["status", "status", 100], "panel": ["status", "status", 100], "drag": ["status", "status", 100],
        "rebuilt": [["od:g1a2b3c4d:c1:run", "status"], ["od:g1a2b3c4d:c2:stand", "status"]],
        "focus": ["status", "name", 100], "unheld": ["name", "name", 5600], "left": ["name", "name", null]}''',
     "один таймер держит общий такт 6 и 3 секунды. Наведение и фокус держат одну строку, меню, панель и перенос держат список. "
     "Перерисовка сохраняет ключ и видимую фразу, снятие паузы возвращает строку к общему такту, уход со страницы снимает таймер"),

    ("view_makes_a_group", '',
     '''await (async () => { const ok = viewOf(); ok.view.click(pressOn({ odListPress: "add", odListHost: "hotel", odListCard: "0" })); await settle();
        const busy = viewOf(); let letGo; busy.log.gate = new Promise((done) => { letGo = done; });
        busy.view.click(pressOn({ odListPress: "add", odListHost: "hotel", odListCard: "0" })); busy.view.click(pressOn({ odListPress: "add", odListHost: "hotel", odListCard: "0" }));
        const during = [busy.log.writes.length, busy.view.listBusy.has("add:hotel|0")]; letGo(); await settle(); await settle();
        const refusal = Object.assign(new Error("GPU 0 of hotel is in the group g9 already: a card is one group's at most"),
                                      { data: { key: "onDemandCardTaken", params: { card: "GPU 0", group: "g9" } } });
        const refused = viewOf({ fail: refusal }); refused.view.click(pressOn({ odListPress: "add", odListHost: "hotel", odListCard: "0" })); await settle();
        const viewer = viewOf({ admin: false }); viewer.view.click(pressOn({ odListPress: "add", odListHost: "hotel", odListCard: "0" })); await settle();
        return { ok: [ok.log.writes, ok.log.refreshes, ok.log.redraws, ok.view.listBusy.size], during, after: busy.view.listBusy.size,
          refused: refused.view.listWords.get("add:hotel|0"), viewer: viewer.log.writes.length }; })()''',
     '''{"ok": [[["/api/on-demand/group/create", {"hostId": "hotel", "cards": [0], "cellIds": []}]], 1, 2, 0], "during": [1, true], "after": 0,
        "refused": "The group was not made: GPU 0 of this machine is in the group g9 already: a card is one group's at most", "viewer": 0}''',
     "«＋ Группа по запросу на GPU 0» — один create с картой и без сборок, без окна; чтение заново и страница заново; пока запрос на проводе, "
     "второе нажатие не уходит; отказ контроллера — словами страницы по его ключу onDemandCardTaken; negative: нажатие зрителя ничего не "
     "пишет"),

    ("show_figures", '', '''(() => {
        const {view}=viewOf(), list={scrollTop:0,getBoundingClientRect:()=>({top:10,bottom:310})};
        const panel={dataset:{tId:ID},closest:s=>s==="[data-machine-legend]"?list:null,
          getBoundingClientRect:()=>({top:200,bottom:420}),querySelector:()=>({focus:()=>{}})};
        view.doc.querySelectorAll=s=>s==='[data-t="on-demand-list-panel"]'?[panel]:[];
        view.figures(ID); return list.scrollTop;
      })()''', '110', "#772: the bottom of the figures panel is brought into the drawer"),

    ("cancel_returns_to_group", '', '''await (async () => {
        const {view}=viewOf({ask:false}), log=[];
        view.doc.querySelectorAll=s=>s==='[data-t="on-demand-list-menu"]'?[{dataset:{tId:ID},
          querySelector:sel=>sel==="[data-ui-menu-toggle]"?{focus:()=>log.push("menu")}:null}]:[];
        view.redraw=()=>log.push("draw");
        view.figures(ID,false); await view.deleteGroup(ID);
        return log;
      })()''', '["menu","draw","menu"]', "#772: both cancellations return to the same group menu"),

    ("save_returns_to_group_menu", '', '''await (async () => {
        const {view}=viewOf(), log=[];
        view.doc.querySelectorAll=s=>s==='[data-t="on-demand-list-menu"]'?[{dataset:{tId:ID},
          querySelector:sel=>sel==="[data-ui-menu-toggle]"?{focus:()=>log.push("menu")}:null}]:[];
        view.redraw=()=>log.push("draw");
        view.panels.add(ID);
        await view.saveFigures(ID, { sliceMinutes: 7, waitSeconds: 10 });
        return log;
      })()''', '["draw","draw","menu"]', "после «Сохранить» панель уходит, а клавиатура встаёт на «…» этой же группы, как после «Отмены»"),

    ("view_figures", '',
     '''await (async () => { const v = viewOf();
        v.view.click(pressOn({ odListPress: "figures", odListGroup: "g1a2b3c4d" }));
        const opened = [v.view.panels.has("g1a2b3c4d"), v.log.redraws];
        const field = (name, value) => ({ name, value, dataset: { odListFigure: "g1a2b3c4d" }, closest: (sel) => (sel === "[data-od-list-figure]" ? field(name, value) : null) });
        v.view.typing({ target: field("sliceMinutes", "7") });
        const typed = v.view.typed.get("g1a2b3c4d");
        v.view.click(pressOn({ odListPress: "cancel", odListGroup: "g1a2b3c4d" }));
        const cancelled = [v.view.panels.has("g1a2b3c4d"), v.view.typed.has("g1a2b3c4d"), v.log.writes.length];
        v.view.click(pressOn({ odListPress: "figures", odListGroup: "g1a2b3c4d" }));
        const form = { dataset: { odListForm: "g1a2b3c4d" }, querySelector: (sel) => ({ '[name="sliceMinutes"]': { value: "7" }, '[name="waitSeconds"]': { value: "0" } })[sel] || null };
        let prevented = 0;
        v.view.submitted({ target: { closest: (sel) => (sel === "[data-od-list-form]" ? form : null) }, preventDefault: () => { prevented += 1; } }); await settle();
        const saved = [v.log.writes, v.view.panels.has("g1a2b3c4d"), prevented];
        const r = viewOf({ fail: new Error("sliceMinutes must be a whole number from 1 to 60, not 0") });
        r.view.panels.add("g1a2b3c4d");
        await r.view.saveFigures("g1a2b3c4d", { sliceMinutes: 0, waitSeconds: 10 });
        return { opened, typed, cancelled, saved, refused: [r.view.panels.has("g1a2b3c4d"), r.view.listWords.get("group:g1a2b3c4d")] }; })()''',
     '''{"opened": [true, 1], "typed": {"sliceMinutes": "7"}, "cancelled": [false, false, 0],
        "saved": [[["/api/on-demand/group/change", {"groupId": "g1a2b3c4d", "sliceMinutes": 7, "waitSeconds": 0}]], false, 1],
        "refused": [true, "The group did not change: sliceMinutes must be a whole number from 1 to 60, not 0"]}''',
     "«Отрезок и ожидание…» открывает панель под головой, набранное держится до «Отмены», которая закрывает панель и забывает его, ничего "
     "не написав; «Сохранить» — один change с двумя числами, и принятая панель закрывается; negative: отказ контроллера оставляет панель "
     "открытой с его словами"),

    ("view_deletes_asking_first", '',
     '''await (async () => { const no = viewOf({ ask: false }); no.view.click(pressOn({ odListPress: "delete", odListGroup: "g1a2b3c4d" })); await settle();
        const yes = viewOf(); yes.view.panels.add("g1a2b3c4d"); yes.view.click(pressOn({ odListPress: "delete", odListGroup: "g1a2b3c4d" })); await settle(); await settle();
        const odd = viewOf(); odd.view.click(pressOn({ odListPress: "launch", odListGroup: "g1a2b3c4d" })); await settle();
        return { no: [no.log.asks, no.log.writes.length], yes: [yes.log.writes, yes.view.panels.has("g1a2b3c4d")], odd: [odd.log.writes.length, odd.log.redraws] }; })()''',
     '''{"no": [["Delete the group? Nothing stops: the assemblies stay where they run."], 0],
        "yes": [[["/api/on-demand/group/delete", {"groupId": "g1a2b3c4d"}]], false], "odd": [0, 0]}''',
     "«Удалить группу…» сначала спрашивает (сборки останутся там, где работают); «нет» — ничего не пишется, «да» — один delete, и открытая "
     "панель уходит с группой; negative: нажатие, которого нет в таблице, ничего не делает"),

    ("view_paints_lines", '',
     '''(() => { const v = viewOf(); const c2 = lineEl("", { odListWhy: "g1a2b3c4d|c2" }); const lost = lineEl("kept", { odListWhy: "g9|c1" });
        v.view.doc = { addEventListener: () => {}, querySelectorAll: (sel) => (sel === "[data-od-list-why]" ? [c2, lost] : []) };
        const realNow = Date.now; Date.now = () => NOW * 1000;
        try { return { painted: v.view.paintList(), again: v.view.paintList(), words: c2.span.textContent, lost: lost.span.textContent,
                       list: v.view.list(NODE).items({ rowOf, cardOf }).map(keyOf) }; } finally { Date.now = realNow; } })()''',
     '''{"painted": 1, "again": 0, "words": "waits its turn · 1 request, 14\u00a0s", "lost": "kept",
        "list": ["od:g1a2b3c4d:5:10", "od:g1a2b3c4d:c1:run", "od:g1a2b3c4d:c2:stand", "od:g1a2b3c4d:c3:stand", "od-end:g1a2b3c4d:kept",
                 "od-add:0"]}''',
     "по такту вид пишет на месте строки сборок групп из того же чтения и часов страницы; второй такт без перемен ничего не пишет; список "
     "страницы вид строит из того же чтения; negative: строку сборки, которой в чтении нет, такт не трогает"),

    # Issue #456: an assembly carried into a group or out of one by the rack's drag (on-demand-drop.js), screen 2 of the mockup of #453.
    ("carry_verdicts_and_words", '',
     '''(() => { const g = groupsOf([group({ admits: ADMITS })])[0]; const off = groupsOf([group({ admits: ADMITS, on: false })])[0];
        const over = (cellId, runs = false, way = "in") => new OnDemandCarry({ cellId, runs, over: { groupId: "g1a2b3c4d", way } });
        const away = new OnDemandCarry({ cellId: "c7" });
        const before454 = groupsOf([group({ admits: undefined })])[0];
        return { verdicts: ["c1", "c7", "c8", "c9", "c5"].map((id) => over(id).verdict(g)), before454: over("c7").verdict(before454),
          words: { stands: over("c7").inWords(g), runs: over("c7", true).inWords(g), off: over("c7").inWords(off), offRuns: over("c7", true).inWords(off),
                   no: over("c8").inWords(g), plain: over("c9").inWords(g), unknown: over("c5").inWords(g), same: over("c1").inWords(g) },
          titles: [over("c8").inTitle(g), over("c9").inTitle(g), over("c7").inTitle(g)],
          out: [over("c1", true, "out").outWords(g), over("c1", false, "out").outWords(g), away.outWords(g)],
          overs: [over("c7").overs(g, "in"), over("c7").overs(g, "out"), away.overs(g, "in"),
                  new OnDemandCarry({ cellId: "c7", over: { groupId: "g9", way: "in" } }).overs(g, "in")],
          from: [over("c1").from([g])?.id ?? null, over("c7").from([g]), new OnDemandCarry({ cellId: "c4" }).from(groupsOf([group({ cells: [cell("c4", "Old", { gone: "x" })] })]))],
          admit: [g.admitOf("c7").may, g.admitOf("c5"), before454.admitOf("c7"), g.cardWords] }; })()''',
     '''{"verdicts": ["same", "ok", "no", "no", "unknown"], "before454": "unknown",
        "words": {"stands": "After confirmation the assembly joins the GPU 1 group. If there is room on the card, the enabled group may start the assembly automatically.",
                  "runs": "After confirmation the assembly joins the GPU 1 group. A restart may be needed.",
                  "off": "After confirmation the assembly joins the GPU 1 group. The group stays off.",
                  "offRuns": "After confirmation the assembly joins the disabled group, finishes its replies and stops.",
                  "no": "Not here: this assembly runs on GPU 0, 1, and the group holds GPU 1",
                  "plain": "Not here: c9 is an assembly of india, the group is on hotel",
                  "unknown": "Release — the controller answers whether the group takes this assembly.", "same": ""},
        "titles": ["c8 runs on GPU 0, 1, the group holds GPU 1",
                   "c9 is an assembly of india, the group is on hotel", ""],
        "out": ["After confirmation the assembly leaves the group, finishes its replies and stops.", "After confirmation the assembly leaves the group and stays stopped.",
                "Drag here — the assembly leaves the group"],
        "overs": [true, false, false, false], "from": ["g1a2b3c4d", null, null], "admit": [true, null, null, "GPU 1"]}''',
     "что несёт перетаскивание: вердикт — контроллера (admits): своя группа, «можно», «нельзя» с ключом и без; ответ без строки для сборки и "
     "контроллер до #454 без admits — «не сказано», а не «нельзя»; слова под указателем — таблица по включённости группы и тому, работает ли "
     "сборка; отказ — словами страницы по ключу (onDemandJoinCard) или фразой контроллера как пришла, целая фраза — в подсказке; место над "
     "группой — путь наружу, под указателем — что будет с работающей и со стоящей; negative: над своей группой слов нет, сборка, которой "
     "флот не знает, ни из какой группы не несётся"),

    ("items_while_carried", '',
     '''(() => { const shown = [group({ admits: ADMITS })];
        const carried = (cellId, over = null, runs = false) => listOf(shown, { carry: new OnDemandCarry({ cellId, runs, over }) });
        const drop = list => itemsOf(list)[0]?.target;
        const look = (items) => { const d = drop(items); return [keyOf(d), (d.html.match(/data-t-state="(\\w+)"/) || [])[1], d.html.includes("data-od-over"), strip(d.html)]; };
        const IN = { groupId: "g1a2b3c4d", way: "in" };
        const member = carried("c1", null, true); const memberOut = carried("c1", { groupId: "g1a2b3c4d", way: "out" }, true);
        const out = member.outsideTarget(), overOut = memberOut.outsideTarget();
        const list = (carry) => listOf(shown, { carry });
        return { away: look(carried("c7")), ok: look(carried("c7", IN)), no: look(carried("c8", IN)), noAway: look(carried("c8")),
          unknown: look(carried("c5", IN)), same: !!drop(carried("c1", IN)), rekeyed: drop(carried("c7")).key !== drop(carried("c7", IN)).key,
          replacement: itemsOf(carried("c7", IN)).slice(1, 4).map((row) => [keyOf(row), row.itemAttrs.includes("data-od-list-replaced")]),
          title: (drop(carried("c8", IN)).html.match(/ title="([^"]*)"/) || [])[1],
          out: [itemsOf(member).map(keyOf).slice(0, 2), out.html.includes('data-od-drop-out="g1a2b3c4d" data-t="on-demand-list-out" data-t-id="g1a2b3c4d"'),
                out.key, strip(out.html), overOut.key, strip(overOut.html), overOut.html.includes("data-od-over")],
          noOut: !!carried("c7", IN).outsideTarget(),
          viewerOut: !!listOf(shown, { admin: false, carry: new OnDemandCarry({ cellId: "c1", over: { groupId: "g1a2b3c4d", way: "out" } }) }).outsideTarget(),
          carried: [list(new OnDemandCarry({ cellId: "c7" })).carried("c7"), list(new OnDemandCarry({ cellId: "c7" })).carried("c1"), list(null).carried("c7")],
          carriable: [list(null).carriable, listOf(shown, { admin: false }).carriable, new OnDemandList({ groups: [], said: null, node: NODE, admin: true }).carriable,
                      new OnDemandList({ groups: groupsOf([{ id: "gX", hostId: "hotel", unreadable: "does not read" }]), said: { answer: answer([]) }, node: NODE, admin: true }).carriable],
          viewer: itemsOf(listOf(shown, { admin: false, carry: new OnDemandCarry({ cellId: "c7", over: IN }) })).some((i) => !!i.target),
          broken: itemsOf(new OnDemandList({ groups: groupsOf([{ id: "gX", hostId: "hotel", unreadable: "does not read" }]), said: { answer: answer([]) }, node: NODE,
                                             admin: true, carry: new OnDemandCarry({ cellId: "c7", over: { groupId: "gX", way: "in" } }) })).some((i) => !!i.target) }; })()''',
     '''{"away": ["od-drop:g1a2b3c4d:ok", "ok", false, "⟦add⟧ Drag an assembly here — any from the list"],
        "ok": ["od-drop:g1a2b3c4d:ok", "ok", true, "After confirmation the assembly joins the GPU 1 group. If there is room on the card, the enabled group may start the assembly automatically."],
        "no": ["od-drop:g1a2b3c4d:no", "no", true, "Not here: this assembly runs on GPU 0, 1, and the group holds GPU 1"],
        "noAway": ["od-drop:g1a2b3c4d:no", "no", false, "⟦add⟧ Drag an assembly here — any from the list"],
        "unknown": ["od-drop:g1a2b3c4d:unknown", "unknown", true, "Release — the controller answers whether the group takes this assembly."],
        "same": false, "rekeyed": false,
        "replacement": [["od:g1a2b3c4d:c1:run", false], ["od:g1a2b3c4d:c2:stand", false], ["od:g1a2b3c4d:c3:stand", false]],
        "title": "c8 runs on GPU 0, 1, the group holds GPU 1",
        "out": [["od:g1a2b3c4d:5:10", "od:g1a2b3c4d:c1:run"], true, "od-out:g1a2b3c4d", "Drag here — the assembly leaves the group",
                "od-out:g1a2b3c4d", "After confirmation the assembly leaves the group, finishes its replies and stops.", true],
        "noOut": false, "viewerOut": false, "carried": [true, false, false], "carriable": [true, false, false, false], "viewer": false, "broken": false}''',
     "пока сборку несут, место броска другой группы говорит вердикт контроллера (data-t-state): ok, no, unknown; под указателем "
     "(data-od-over) — что будет или почему нельзя, целая фраза контроллера — в подсказке; ключ места сохраняется, "
     "строки остаются на месте, «Вне групп» принимает участника его группы; несомая "
     "строка — та, что несут; переносить можно у администратора с прочитанными группами; negative: у зрителя, у нечитаемой группы и у "
     "сборки вне группы места «вынести» нет, а над своей группой место не загорается"),

    ("drop_carries_places_and_hover", '',
     '''(() => { const shown = [group({ admits: ADMITS })]; const v = viewOf({ shown });
        const viewer = viewOf({ admin: false, shown }); const unread = viewOf({ shown }); unread.view.read = () => null;
        const broken = viewOf({ shown: [{ id: "gX", hostId: "hotel", unreadable: "does not read" }] });
        const runs = [{ group: "holds" }, { group: "coming" }, { group: "holds", motion: "stop" }, { group: "bench" }, {}].map((facts) => OnDemandDrop.runs(facts));
        const before = v.view.drop.place(under({ odListGroup: "g1a2b3c4d" }));
        v.view.drop.take("c8", { group: "bench" });
        const carry = [v.view.drop.carry.cellId, v.view.drop.carry.runs, v.view.list(NODE).carry === v.view.drop.carry];
        const places = [v.view.drop.place(under({ odDropOut: "g1a2b3c4d", odListGroup: "g1a2b3c4d" })), v.view.drop.place(under({ odListGroup: "g1a2b3c4d" })),
                        v.view.drop.place(under({})), v.view.drop.place(null)];
        const hover = [v.view.drop.hover({ groupId: "g1a2b3c4d", way: "in" }), { ...v.view.drop.carry.over }, v.view.drop.hover({ groupId: "g1a2b3c4d", way: "out" }),
                       v.view.drop.hover(null), v.view.drop.carry.over, v.view.drop.hover({ groupId: "g9", way: "in" })];
        v.view.drop.take("c7", { group: "holds" });
        const mayHover = [v.view.drop.hover({ groupId: "g1a2b3c4d", way: "in" }), v.view.drop.carry.runs];
        v.view.drop.end();
        // A viewer's drag of the lanes (a start or a stop is not theirs to say, the controller refuses it) carries nothing to the groups.
        viewer.view.drop.take("c1", { group: "holds" });
        const viewerTake = [viewer.view.drop.carry, viewer.view.drop.place(under({ odListGroup: "g1a2b3c4d" })), viewer.view.drop.hover({ groupId: "g1a2b3c4d", way: "in" })];
        return { carries: [v.view.drop.carries(), viewer.view.drop.carries(), unread.view.drop.carries(), broken.view.drop.carries()], runs, before, carry, places, viewerTake,
          hover, mayHover, ended: [v.view.drop.carry, v.view.drop.hover({ groupId: "g1a2b3c4d", way: "in" }), v.view.drop.place(under({ odListGroup: "g1a2b3c4d" }))] }; })()''',
     '''{"carries": [true, false, false, false], "runs": [true, true, false, false, false], "before": null, "carry": ["c8", false, true],
        "places": [{"groupId": "g1a2b3c4d", "way": "out"}, {"groupId": "g1a2b3c4d", "way": "in"}, null, null],
        "hover": [true, {"groupId": "g1a2b3c4d", "way": "in"}, false, false, null, false], "mayHover": [false, true], "ended": [null, false, null],
        "viewerTake": [null, null, false]}''',
     "перенос: несёт только администратор, у которого группы прочитаны и хоть одна читается; работает — на полосах или в пути, без начатой "
     "остановки; место под указателем — «вынести» над группой раньше раздела, раздел группы целиком — «в группу»; наведение на группу, что "
     "сборку не берёт, говорит «нельзя» (метка у указателя краснеет); список читает ту же несомую сборку; negative: пока ничего не несут — места "
     "нет, после конца — тоже, зрителю и без чтения — не несётся"),

    ("automatic_start_warning", "",
     """await (async()=>{
       const conditions={en:"If there is room on the card",ru:"Если на карте есть место",de:"Wenn auf der Karte Platz ist",
         es:"Si hay espacio en la tarjeta",zh:"如果显卡有足够的空间",ar:"إذا توفرت مساحة على البطاقة"};
       const seen=[];
       try {
         for (const [lang,condition] of Object.entries(conditions)) {
           await I.setLang(lang);
           const {view,log}=viewOf({shown:[group({admits:ADMITS})],ask:false});
           const place={groupId:"g1a2b3c4d",way:"in"};
           view.drop.take("c7",{group:"bench"});
           const tip=view.drop.carry.inWords(view.listGroup(place.groupId));
           await view.drop.drop(place);
           const effect=I.t("buildMoveIdle");
           if (effect.includes(condition) && tip.includes(effect) && tip.includes("GPU 1")
             && log.asks.length===1 && log.asks[0].includes(effect) && !log.writes.length
             && !I.t("onDemandDropInOff",{card:"GPU 1"}).includes(effect)) seen.push(lang);
         }
       } finally { await I.setLang("en"); }
       return seen;
     })()""", '["en","ru","de","es","zh","ar"]',
     "stopped addition to an enabled group explains the space condition in the question and hover in each language"),

    ("fresh_admission", "",
     """await (async()=>{
       const test=async change=>{
         const g=group({admits:ADMITS});
         const {view,log}=viewOf({shown:[g]});
         let finish, chosen="c7";
         view.selection=()=>chosen;
         view.preview=()=>new Promise(done=>{finish=done});
         view.drop.take("c7");
         const place={groupId:g.id,way:"in"};
         const pending=view.drop.drop(place);
         view.drop.end();
         if(log.asks.length||log.writes.length)return "premature";
         if(change==="role")view.admin=()=>false;
         if(change==="pick")chosen="c8";
         if(change==="deny")g.admits=[{...ADMITS[0],may:false,error:"withdrawn"}];
         finish(change!=="error");
         await pending;
         return [log.asks.length,log.writes.map(([path])=>path)];
       };
       return Promise.all(["role","pick","deny","error","same"].map(test));
     })()""", '[[0,[]],[0,[]],[0,[]],[0,[]],[1,["/api/on-demand/group/add"]]]',
     "wait for admission and reject stale selection, permission loss and failed or revoked preview"),

    ("a_drop_says_why_the_groups_did_not_read", "",
     """await (async()=>{
       const run=async error=>{
         const {view,log}=viewOf({shown:[group({admits:ADMITS})]}), read=view.read;
         let finish;
         view.preview=()=>new Promise(done=>{finish=done});
         view.drop.take("c7");
         const pending=view.drop.drop({groupId:ID,way:"in"});
         view.drop.end();
         view.read=()=>({...read(),error});
         finish(false);
         const took=await pending;
         return [took,log.writes.length,view.drop.refusal.words];
       };
       return [await run("The caravan did not answer"),await run(undefined)];
     })()""", json.dumps([[False, 0, "The caravan did not answer"], [False, 0, "The groups changed. Refresh the group list before moving assembly c7."]]),
     "#787, В2: группы перед переносом не прочитались — окно говорит причину чтения, как она сказана, и ничего не пишет; причины нет — что группы изменились"),

    ("test_transfer_confirmation", '',
     r'''await (async () => {
       // #733/#734. The ordinary admission refuses this member. Only the transfer preview authorises a move.
       const cellId = "c10000001", fromGroupId = "g10000001", toGroupId = "g20000002";
       const expected = { hostId: NODE.id, from: { cards: [0], on: true, cellIds: [cellId] },
         to: { cards: [1], on: true, cellIds: [] }, runningCard: 0, revision: "rev-test-6" };
       const source = group({ id: fromGroupId, cards: [0], cells: [cell(cellId, "Qwen")], switch: null, transfers: [] });
       source.cells[0].run = {state:"ready", card:0, revision:expected.revision};
       const target = group({ id: toGroupId, cells: [], switch: null,
         admits: [{ cellId, may: false, key: "onDemandJoinOtherGroup", params: { group: fromGroupId } }],
         transfers: [{ cellId, fromGroupId, may: true, error: null, key: null, params: null, expected }] });
       const { view, log } = viewOf({ shown: [source, target] });
       const snapshot = { answer: { ...answer([source, target]), transferVersion: 1 } };
       view.read = () => snapshot;
       let reply;
       view.ask = words => new Promise(done => { log.asks.push(words); reply = done; });
       const place = { groupId: toGroupId, way: "in" };
       view.drop.take(cellId, { group: "holds" });
       view.drop.hover(place);
       const pending = view.drop.drop(place);
       view.drop.end();
       await settle();
       const before = [log.asks.length, log.writes.slice()];
       reply?.(false);
       await pending;
       await settle();
       return [before, log.writes, source.cells.map(c => c.cellId), target.cells.length];
     })()''',
     '''[[1, []], [], ["c10000001"], 0]''',
     "#733: перенос между группами спрашивает один раз, до ответа и после отмены нет записи и смены состава"),

    ("test_transfer_and_unread_settings", '',
     r'''await (async () => {
       const cellId = "c10000001", fromGroupId = "g10000001", toGroupId = "g20000002";
       const expected = { hostId: NODE.id, from: { cards: [0], on: true, cellIds: [cellId] },
         to: { cards: [1], on: true, cellIds: [] }, runningCard: 0, revision: "rev-test-6" };
       const source = group({ id: fromGroupId, cards: [0], cells: [cell(cellId, "Qwen")], switch: null, transfers: [] });
       source.cells[0].run = {state:"ready", card:0, revision:expected.revision};
       const target = group({ id: toGroupId, cells: [], switch: null, transfers: [{ cellId, fromGroupId, may: true, error: null, key: null, params: null, expected }] });
       const fail = Object.assign(new Error("in English"), { status: 409, data: { error: "in English", key: "settingsUnread", params: { file: "admin.json", why: "the file is empty" } } });
       const out = [];
       for (const reads of [true, false]) {
         const { view, log } = viewOf({ shown: [source, target], fail });
         const snapshot = { answer: { ...answer([source, target]), transferVersion: 1 } };
         view.read = () => snapshot; view.refresh = async () => reads;
         const place = { groupId: toGroupId, way: "in" };
         view.drop.take(cellId, { group: "holds" }); view.drop.hover(place);
         const sent = view.drop.drop(place); view.drop.end();
         out.push([await sent, log.writes.map(([path]) => path), view.drop.refusal?.words ?? ""]);
       }
       return out;
     })()''',
     json.dumps([[False, ["/api/on-demand/group/transfer"], "The caravan did not read its settings file admin.json: the file is empty. Nothing was changed. Repair the file and restart the caravan, "
                  "or load the settings from a file on the System page."]] * 2, ensure_ascii=False),
     "Н103: перенос между группами Караван не взял, потому что не прочёл свои настройки: сказаны слова отказа, а не «итог неизвестен» и не молчание"),

    ("test_stopped_confirmation", '',
     r'''await (async () => {
       const run = async (way) => {
         const { view, log } = viewOf({ shown: [group({ admits: ADMITS })], ask: false });
         await dragTo(view, way === "in" ? "c7" : "c3", way);
         return [log.asks.length, log.writes];
       };
       return [await run("in"), await run("out")];
     })()''',
     '''[[1, []], [1, []]]''',
     "#733: отмена добавления или вывода остановленной сборки исключает немедленную запись"),

    ("test_transfer_messages", '',
     r'''await (async () => {
       const result = [];
       try {
         for (const lang of ["ar", "de", "en", "es", "ru", "zh"]) {
           await I.setLang(lang);
           const messages = ["onDemandTransferChanged", "onDemandTransferBusy", "onDemandTransferSave"].map(key =>
             I.errorWords({ data: { key, params: { cell: "c10000001" }, error: "fallback" } }));
           result.push(new Set(messages).size === 3 && messages.every(m => m.includes("c10000001") && !m.includes("{cell}")));
         }
       } finally { await I.setLang("en"); }
       return result;
     })()''',
     '''[true, true, true, true, true, true]''',
     "#734: все три причины различимы и содержат номер сборки на шести языках"),

    ("drop_sends_one_request", '',
     '''await (async () => { const shown = [group({ admits: ADMITS })];
        // What a drop sends, in the drag's own order: the drop told, the drag over at once (`end`), then the request on its way.
        const run = async (cellId, facts, place, over = {}) => { const v = viewOf({ shown, ...over });
          v.view.drop.take(cellId, facts); v.view.drop.hover(place); const sent = v.view.drop.drop(place); v.view.drop.end(); const took = await sent;
          await settle();
          const words = [...v.view.listWords.values()];
          if (v.view.drop.refusal) words.push(v.view.drop.refusal.words);
          return { took, writes: v.log.writes, asks: v.log.asks, opts: v.log.opts, rereads: v.log.rereads, words }; };
        const IN = { groupId: "g1a2b3c4d", way: "in" }; const OUT = { groupId: "g1a2b3c4d", way: "out" };
        const keyed = Object.assign(new Error("c7 runs on GPU 0, the group holds GPU 1"), { data: { key: "onDemandJoinCard", params: { cell: "c7", runs: "GPU 0", holds: "GPU 1" } } });
        const lone = viewOf({ shown: [group({ cells: [cell("c1", "Flash-Basalt", { mark: "open" })] })] });
        const offView = viewOf({ shown: [group({ on: false })] });
        return { stoppedIn: await run("c7", { group: "bench" }, IN), runningIn: await run("c7", { group: "holds" }, IN),
          runningIntoOff: await run("c7", { group: "holds" }, IN, { ask: false, shown: [group({ on: false, admits: ADMITS })] }),
          refusedIn: await run("c8", { group: "bench" }, IN), sameIn: await run("c1", { group: "holds" }, IN), unknownIn: await run("c5", { group: "bench" }, IN),
          controllerSaysNo: await run("c7", { group: "bench" }, IN, { fail: keyed }),
          runningOut: await run("c1", { group: "holds" }, OUT), runningOutNo: await run("c1", { group: "holds" }, OUT, { ask: false }),
          standingOut: await run("c3", { group: "bench" }, OUT),
          notStopped: await run("c3", { group: "bench" }, OUT, { said: { ok: true, stopped: { sent: true, hostId: "hotel", ok: false, error: "no scout has reported" } } }),
          notMemberOut: await run("c7", { group: "bench" }, OUT), noGroup: await run("c7", { group: "bench" }, { groupId: "g9", way: "in" }),
          viewer: await run("c7", { group: "bench" }, IN, { admin: false }),
          noCarry: await (async () => { const v = viewOf({ shown }); return [await v.view.drop.drop(IN), v.log.writes.length]; })(),
          roleGone: await (async () => { const v = viewOf({ shown }); v.view.drop.take("c7", { group: "bench" }); v.view.admin = () => false;
                                         return [await v.view.drop.drop(IN), v.log.writes.length]; })(),
          questions: [await outQuestion(lone), await outQuestion(offView)] }; })()''',
     r'''{"stoppedIn": {"took": true, "writes": [["/api/on-demand/group/add", {"groupId": "g1a2b3c4d", "cellId": "c7"}]], "asks": ["c7\nFrom Outside groups to GPU 1 · NVIDIA GeForce RTX 5090 · On.\nIf there is room on the card, the enabled group may start the assembly automatically."], "opts": [{"title": "Move an assembly into the group", "confirmLabel": "Move an assembly into the group"}], "rereads": 1, "words": []},
        "runningIn": {"took": true, "writes": [["/api/on-demand/group/add", {"groupId": "g1a2b3c4d", "cellId": "c7"}]], "asks": ["c7\nFrom Outside groups to GPU 1 · NVIDIA GeForce RTX 5090 · On.\nThe assembly will finish its replies. It may need to restart on the new GPU."], "opts": [{"title": "Move an assembly into the group", "confirmLabel": "Move an assembly into the group"}], "rereads": 1, "words": []},
        "runningIntoOff": {"took": false, "writes": [], "asks": ["c7\nFrom Outside groups to GPU 1 · NVIDIA GeForce RTX 5090 · Off.\nThe destination group will stay off. It will reject requests until switched on. The assembly will finish its replies and stop without restarting."], "opts": [{"title": "Move an assembly into the group", "confirmLabel": "Move an assembly into the group"}], "rereads": 0, "words": []},
        "refusedIn": {"took": false, "writes": [], "asks": [], "opts": [], "rereads": 0, "words": ["The assembly did not join the group: this assembly runs on GPU 0, 1, and the group holds GPU 1"]},
        "sameIn": {"took": false, "writes": [], "asks": [], "opts": [], "rereads": 0, "words": []},
        "unknownIn": {"took": false, "writes": [], "asks": [], "opts": [], "rereads": 0, "words": ["The controller did not report which assemblies can move."]},
        "controllerSaysNo": {"took": false, "writes": [["/api/on-demand/group/add", {"groupId": "g1a2b3c4d", "cellId": "c7"}]], "asks": ["c7\nFrom Outside groups to GPU 1 · NVIDIA GeForce RTX 5090 · On.\nIf there is room on the card, the enabled group may start the assembly automatically."], "opts": [{"title": "Move an assembly into the group", "confirmLabel": "Move an assembly into the group"}], "rereads": 0, "words": ["The assembly did not join the group: this assembly runs on GPU 0, and the group holds GPU 1"]},
        "runningOut": {"took": true, "writes": [["/api/on-demand/group/remove", {"groupId": "g1a2b3c4d", "cellId": "c1"}]], "asks": ["Flash-Basalt · c1\nFrom GPU 1 · NVIDIA GeForce RTX 5090 · On to Outside groups.\nFlash-Basalt · c1 finishes its answers and stops. GPU 1 goes to the group's next assembly."], "opts": [{"title": "Take the assembly out of the group?", "confirmLabel": "Take out and stop"}], "rereads": 1, "words": []},
        "runningOutNo": {"took": false, "writes": [], "asks": ["Flash-Basalt · c1\nFrom GPU 1 · NVIDIA GeForce RTX 5090 · On to Outside groups.\nFlash-Basalt · c1 finishes its answers and stops. GPU 1 goes to the group's next assembly."], "opts": [{"title": "Take the assembly out of the group?", "confirmLabel": "Take out and stop"}], "rereads": 0, "words": []},
        "standingOut": {"took": true, "writes": [["/api/on-demand/group/remove", {"groupId": "g1a2b3c4d", "cellId": "c3"}]], "asks": ["Mini-Llama · c3\nFrom GPU 1 · NVIDIA GeForce RTX 5090 · On to Outside groups.\nThis action does not start the assembly."], "opts": [{"title": "Take the assembly out of the group?", "confirmLabel": "Take out of the group"}], "rereads": 1, "words": []},
        "notStopped": {"took": true, "writes": [["/api/on-demand/group/remove", {"groupId": "g1a2b3c4d", "cellId": "c3"}]], "asks": ["Mini-Llama · c3\nFrom GPU 1 · NVIDIA GeForce RTX 5090 · On to Outside groups.\nThis action does not start the assembly."], "opts": [{"title": "Take the assembly out of the group?", "confirmLabel": "Take out of the group"}], "rereads": 1, "words": ["Taken out of the group, and did not stop: no scout has reported"]},
        "notMemberOut": {"took": false, "writes": [], "asks": [], "opts": [], "rereads": 0, "words": ["The groups changed. Refresh the group list before moving assembly c7."]},
        "noGroup": {"took": false, "writes": [], "asks": [], "opts": [], "rereads": 0, "words": []},
        "viewer": {"took": false, "writes": [], "asks": [], "opts": [], "rereads": 0, "words": []},
        "noCarry": [false, 0],
        "roleGone": [false, 0],
        "questions": ["Flash-Basalt · c1\nFrom GPU 1 · NVIDIA GeForce RTX 5090 · On to Outside groups.\nFlash-Basalt · c1 finishes its answers and stops.", "Flash-Basalt · c1\nFrom GPU 1 · NVIDIA GeForce RTX 5090 · Off to Outside groups.\nFlash-Basalt · c1 finishes its answers and stops."]}''',
     "бросок шлёт один запрос: в группу — add {groupId, cellId} для остановленной и работающей одинаково, после вопроса и без switchOn; из группы "
     "— remove, работающая — после вопроса словами макета («доведёт ответы и остановится», «Вынести и остановить»), стоящая — после вопроса; "
     "после принятого — флот читается заново; отказ при добавлении виден отдельно от состояния карты; машина не остановила — "
     "так и сказано; без вердикта (unknown) нет записи; negative: вердикт «нельзя» и своя группа не шлют ничего, «нет» на вопрос — "
     "ничего, «вынести» не своей группы, чужая группа, зритель и бросок без несомой сборки — ничего; у выключенной и одинокой группы вопрос не "
     "обещает, что карту возьмёт следующая"),

    ("drop_conflict_and_cancel", '',
     '''await (async () => {
        const params = { cell:"c7", twin:"c2", name:"<shared>", host:"sabre" };
        const place = { groupId:"g1a2b3c4d", way:"in" };
        const refused = { cellId:"c7", may:false, key:"onDemandJoinTwin", params };
        const {view,log} = viewOf({shown:[group({admits:[refused]})]});
        const missing = [];
        try {
          for (const lang of ["ar","de","en","es","ru","zh"]) {
            await I.setLang(lang);
            for (const key of ["onDemandJoinTwin","onDemandJoinMachineTwin"]) {
              refused.key = key;
              view.drop.take("c7");
              view.drop.hover(place);
              await view.drop.drop(place);
              view.drop.end();
              const html = headOf(view.list(NODE)).html;
              if (!["c7","c2","&lt;shared&gt;","MODEL_NAME",'role="alert"'].every(x => html.includes(x))
                  || html.includes("<shared>")) missing.push([lang,key]);
            }
          }
        } finally { await I.setLang("en"); }
        const late = viewOf({shown:[group({admits:ADMITS})],fail:new Error("late")});
        let release;
        late.log.gate = new Promise(resolve=>{release=resolve;});
        late.view.drop.take("c7");
        const sent = late.view.drop.drop(place);
        late.view.drop.end();
        late.view.drop.take("c8"); late.view.drop.hover(place); late.view.drop.end();
        release(); await sent;
        return [missing,log.writes.length,late.view.drop.refusal];
      })()''',
     '''[[],0,null]''',
     "#732: оба номера и общее имя на шести языках, разметка экранирована. Поздний ответ не выдаёт отмену нового переноса за отказ"),

    ("drop_words_ru", '',
     '''await (async () => { await I.setLang("ru");
        try { const g = groupsOf([group({ admits: ADMITS })])[0]; const over = (cellId, runs = false, way = "in") => new OnDemandCarry({ cellId, runs, over: { groupId: "g1a2b3c4d", way } });
              const v = viewOf({ shown: [group({ admits: ADMITS })], ask: false });
              const hint = (group) => itemsOf(listOf([group], { carry: new OnDemandCarry({ cellId: "c7" }) }))[0].target.html;
              return [over("c7").inWords(g), over("c8").inWords(g), over("c1", true, "out").outWords(g), await outQuestion(v),
                      strip(hint(group({ cells: [], on: false }))), strip(hint(group())), I.t("onDemandOutAskTitle"),
                      I.t("onDemandOutAskPress")]; } finally { await I.setLang("en"); } })()''',
     r'''["После подтверждения сборка войдёт в группу GPU 1. Если на карте есть место, включённая группа может сама запустить сборку.", "Сюда нельзя: эта сборка работает на GPU 0, 1, а группа держит GPU 1", "После подтверждения сборка выйдет из группы, завершит ответы и остановится.", "Flash-Basalt · c1\nОткуда — GPU 1 · NVIDIA GeForce RTX 5090 · Включена. Куда — Вне групп.\nFlash-Basalt · c1 доведёт ответы и остановится. GPU 1 возьмёт следующая сборка группы.", "⟦add⟧ Пустая группа: перетащите сюда сборки, потом включите", "⟦add⟧ Перетащите сюда сборку — любую из списка", "Вынести сборку из группы?", "Вынести и остановить"]''',
     "по-русски — слова макета #453, экраны 1 и 2: «После подтверждения сборка войдёт в группу GPU 1. Если на карте есть место, включённая группа может сама запустить сборку.», "
     "«Сюда нельзя: …», «После подтверждения сборка выйдет из группы, завершит ответы и остановится.», вопрос «Вынести сборку из группы?» с «Вынести и "
     "остановить», «⟦add⟧ Перетащите сюда сборку — любую из списка» и у пустой выключенной группы «⟦add⟧ Пустая группа: перетащите сюда сборки, потом включите»"),

    ("switch_state_in_header", '',
     r'''await (async () => { await I.setLang("ru");
        try {
          const on = headOf(listOf([group()]));
          const off = headOf(listOf([group({ on: false })]));
          const empty = headOf(listOf([group({ on: false, cells: [] })]));
          const shown = [group({ cards: [2], on: false }), group({ id: "g2", cards: [1] }), group({ id: "g3", cards: [0] })];
          const list = listOf(shown);
          // The switch, the word beside it, what the card's name and the rest of the heading say in their hints, the state a test reads.
          const describe = (over, admin = true) => {
            const { html } = headOf(listOf([group(over)], { admin }));
            const hint = (cls) => strip(html.match(new RegExp('class="' + cls + '"[^>]*? title="([^"]*)"'))?.[1] || "");
            return [html.match(/role="switch" aria-checked="(true|false)"/)?.[1] ?? null,
              strip(html.match(/data-od-list-state="[^"]*">.*?<span>[^<]*<\/span>/)?.[0]?.split(">").slice(1).join(">") || ""),
              hint("on-demand-list-cap"), hint("build-fold"), html.match(/data-t="on-demand-list-group"[^>]* data-t-state="([a-z]+)"/)?.[1]];
          };
          const drop = (on) => itemsOf(listOf([group({ on })], { carry: new OnDemandCarry({ cellId: "c7" }) }))[0].target.html;
          return { on: describe({}), off: describe({ on: false }), unknown: describe({ on: undefined }), viewer: describe({}, false),
            unknownViewer: describe({ on: undefined }, false),
            emptyCanSwitch: empty.html.includes('role="switch"'),
            rekeyed: on.key !== off.key,
            stableOpen: on.key === headOf(listOf([group()], { openMenu: ID })).key,
            colors: [2, 1, 0, 3].map((index) => list.cardGroup(index)),
            dropStable: drop(true) === drop(false) };
        } finally { await I.setLang("en"); } })()''',
     '''{"on": ["true", "Включена", "GPU 1 · RTX 5090", "", "on"],
        "off": ["false", "Выключена", "GPU 1 · RTX 5090", "", "off"],
        "unknown": [null, "", "GPU 1 · RTX 5090 Контроллер не сообщил состояние группы.", "Контроллер не сообщил состояние группы.", "unknown"],
        "viewer": [null, "Включена", "GPU 1 · RTX 5090", "", "on"],
        "unknownViewer": [null, "", "GPU 1 · RTX 5090 Контроллер не сообщил состояние группы.", "Контроллер не сообщил состояние группы.", "unknown"],
        "emptyCanSwitch": true, "rekeyed": true, "stableOpen": true,
        "colors": [{"labelSeries": null}, {"labelSeries": 2, "caption": "Сборок: 1 · Flash-Basalt"}, {"labelSeries": 4}, null], "dropStable": true}''',
     "переключатель говорит состояние группы. Неизвестное состояние говорит подсказка заголовка группы, и у зрителя тоже (#737, замечание 9). У зрителя нет переключателя. "
     "при смене состояния ключ головы меняется; открытие обычного меню сохраняет голову и фокус; рамка переноса с составом на месте; "
     "вторая группа синяя даже при выключенной первой, третья повторяет первую"),

    ("refused_switch_wears_a_mark", '',
     r'''await (async () => {
        const held = switchStand({ on: false, heldBy });
        const on = switchStand({ on: false, heldBy }, heldError());
        const net = switchStand({ on: false }, new TypeError("Failed to fetch"));
        const off = switchStand({}, new Error("the card is being cleared"));
        await on.press(); await net.press(); await off.press();
        const foot = (stand) => itemsOf(stand.view.list(NODE)).find((item) => item.itemCls?.endsWith("--end")).html;
        return { held: held.look("holds the card"), on: on.look(HELD()), net: net.look("Failed to fetch"), off: off.look("being cleared"),
          reason: HELD(), feet: [held, on, net, off].map((stand) => strip(foot(stand))) };
     })()''',
     json.dumps({
         "held": {"mark": None, "on": "false", "hint": SHARED, "seen": False, "ways": False},
         "on": {"mark": ["!", HELD, HELD], "on": "false", "hint": HELD + " " + SHARED, "seen": False, "ways": False},
         "net": {"mark": ["!", "Failed to fetch", "Failed to fetch"], "on": "false", "hint": "Failed to fetch " + SHARED, "seen": False, "ways": False},
         "off": {"mark": ["!", "the card is being cleared", "the card is being cleared"], "on": "true", "hint": "the card is being cleared " + RESERVED, "seen": False, "ways": False},
         "reason": HELD, "feet": ["", "", "", ""]}, ensure_ascii=False),
     "#737, замечание 9: отказ переключателю — знак «!» без слов. Причину говорят подсказка и имя знака и подсказка переключателя, переключатель стоит, где стоял. "
     "Так при занятой карте, при сбое сети и при отказе выключить. Рамки и двух кнопок нет. negative: карту держит чужая сборка, а отказа не было — знака нет"),

    ("refusal_mark_lasts_until_the_next_press", '',
     r'''await (async () => {
        const again = switchStand({ on: false, heldBy }, heldError(), true);
        await again.press();
        let release;
        const gate = new Promise((done) => { release = done; });
        const write = again.view.write;
        again.view.write = async (...args) => { await gate; return write(...args); };
        const sent = again.press(); await settle();
        const retried = [again.look().mark]; release(); await sent; retried.push(again.look().mark, again.look().hint);
        const other = switchStand({ on: false, heldBy }, heldError());
        await other.press();
        const switched = [];
        for (const on of [true, false]) { other.shown[0].on = on; switched.push(other.look().mark, other.view.switchRefusal(ID)); }
        const twice = switchStand({ on: false }, heldError(), new TypeError("Failed to fetch"));
        await twice.press(); await twice.press();
        const silent = switchStand({ on: false }, heldError());
        await silent.press();
        const quiet = [];
        for (const on of [undefined, false]) { silent.shown[0].on = on; quiet.push(silent.look().mark?.[1] ?? null); }
        const cancelled = switchStand({}, new Error("the card is being cleared"));
        await cancelled.press();
        cancelled.view.ask = async () => false;
        await cancelled.press();
        const lost = switchStand({ on: false });
        lost.view.write = async () => { lost.shown[0].on = true; throw new TypeError("Failed to fetch"); };
        await lost.press();
        const viewer = switchStand({ on: false }, heldError());
        await viewer.press();
        viewer.view.admin = () => false;
        return { retried, switched, twice: twice.look(HELD()), quiet, cancelled: cancelled.look().mark[1], lost: [lost.look().mark, lost.look().on],
          viewer: [viewer.look().mark, viewer.look().on, groupHtml(viewer.view.list(NODE)).includes("cannot take the card")] };
     })()''',
     json.dumps({
         "retried": [None, None, RESERVED],
         "switched": [None, "", None, ""],
         "twice": {"mark": ["!", "Failed to fetch", "Failed to fetch"], "on": "false", "hint": "Failed to fetch " + SHARED, "seen": False, "ways": False},
         "quiet": [None, HELD], "cancelled": "the card is being cleared", "lost": [None, "true"], "viewer": [None, "", False]}, ensure_ascii=False),
     "#737, замечание 9: знак стоит до следующего нажатия и уходит с ним; второй отказ подряд говорит свою причину; группу тем временем включил другой — знака нет, "
     "и он не возвращается, когда её снова выключат; пока состояние группы неизвестно, знака нет; отменённый вопрос его не снимает; ответ потерян, а группа "
     "переключилась — отказа не было; зритель не видит ни переключателя, ни знака, ни причины"),

    ("refusal_is_said_aloud_once", '',
     r'''await (async () => {
        const run = async (stand, presses = 1, then = () => {}) => {
          const heard = [];
          stand.view.doc.querySelector = (sel) => sel === '[data-t="on-demand-list-voice"]' ? { set textContent(words) { heard.push(words); } } : null;
          for (let i = 0; i < presses; i += 1) await stand.press();
          then(stand.shown[0]);
          stand.view.redraw(); stand.look(); stand.look();
          return heard;
        };
        const cancelled = switchStand({}, new Error("the card is being cleared"));
        await cancelled.press();
        cancelled.view.ask = async () => false;
        const lost = switchStand({ on: false });
        lost.view.write = async () => { lost.shown[0].on = true; throw new TypeError("Failed to fetch"); };
        return { refused: await run(switchStand({ on: false, heldBy }, heldError())), twice: await run(switchStand({ on: false }, heldError(), new TypeError("Failed to fetch")), 2),
          taken: await run(switchStand({ on: false }, true)), cancelled: await run(cancelled), lost: (await run(lost)).filter(Boolean),
          other: await run(switchStand({ on: false }, heldError()), 1, (group) => { group.on = true; }) };
     })()''',
     json.dumps({"refused": [HELD], "twice": [HELD, "Failed to fetch"], "taken": [], "cancelled": [], "lost": [], "other": [HELD, ""]}, ensure_ascii=False),
     "#737, замечание 9: отказ звучит один раз, когда появился: причина пишется в область списка, которую рисуют пустой. Перерисовка, отмена вопроса и потерянный "
     "ответ на принятое нажатие ничего не говорят. Группу включил другой — область снова пуста: старой причины в ней нет"),

    ("switch_writes_and_refreshes", '',
     '''await (async () => {
        const off = viewOf({ shown: [group({ on: false })] });
        const on = viewOf();
        const stale = viewOf();
        const cancelled = viewOf({ ask: false });
        const viewer = viewOf({ admin: false, shown: [group({ on: false })] });
        const unknown = viewOf({ shown: [group({ on: undefined })] });
        const v = off.view;
        let release;
        off.log.gate = new Promise((done) => { release = done; });
        v.click({ ...pressGroup("switch"), button: 2 });
        v.click(pressGroup("switch"));
        const kept = await v.switchGroup(ID);
        const busy = v.listBusy.has(OnDemandList.groupKey(ID));
        release(); await settle();
        stale.view.click(pressGroup("switch"));
        await on.view.switchGroup(ID);
        await cancelled.view.switchGroup(ID);
        viewer.view.click(pressGroup("switch"));
        await unknown.view.switchGroup(ID);
        const read = ({ log }) => [log.writes, log.asks.length, log.refreshes, log.rereads];
        return [read(off), read(on), read(cancelled), read(viewer), read(unknown), read(stale), kept, busy];
     })()''',
     '''[[[["/api/on-demand/group/switch", {"groupId":"g1a2b3c4d","on":true}]],0,1,1],
         [[["/api/on-demand/group/switch", {"groupId":"g1a2b3c4d","on":false}]],1,1,1],
         [[],1,0,0],[[],0,0,0],[[],0,0,0],[[],0,0,0],false,true]''',
     "обычное переключение отправляет одну операцию и перечитывает группы и флот; выключение спрашивает; "
     "повтор, правый щелчок, отмена, зритель, устаревшая кнопка и неизвестное состояние ничего не отправляют"),

    ("denied_take_has_a_keyboard_hint", '',
     '''(() => {
        const list = listOf([group({on:false,heldBy,admits:[{cellId:"c7",may:false,error:"Too <large>"}]})]);
        const groupRow = list.groups[0], html = list.recover(groupRow,groupRow.onlyHolder,false);
        return [html.includes('tabindex="0"'),html.includes('role="tooltip">Too &lt;large&gt;</span>'),html.includes(" disabled>")];
     })()''',
     '[true,true,true]', "#772: the reason for a disabled take is available on focus, without enabling the button"),

    ("switch_recovers_only_after_the_controller_refuses", '',
     r'''await (async () => {
        const run = async (action, admit = ADMITS[0], blockers = heldBy) => {
          const v = viewOf({ shown: [group({ on: false, heldBy: blockers, admits: [admit] })] });
          // Who draws the two ways out asks these of the list (#754): the group's last switch was refused for its holder, and there is one holder.
          const ways = () => { const list = v.view.list(NODE), [one] = list.groups; return list.blocked.has(ID) && one.onlyHolder ? list.recover(one, one.onlyHolder, false) : ""; };
          const before = ways();
          v.view.write = async (path, body) => { v.log.writes.push([path, body]); if (v.log.writes.length === 1) throw heldError(); return { ok: true }; };
          const early = await v.view.switchGroup(ID, action, "c7");
          await v.view.switchGroup(ID);
          const refused = ways(), drawer = switchOf(v.view.list(NODE), "cannot take the card");
          const buttons = ["take-and-switch", "stop-and-switch"].map((key) => {
            const button = refused.match(new RegExp('<button[^>]*data-od-list-press="' + key + '"[^>]*>'))?.[0];
            return button ? (button.includes(" disabled") ? "disabled" : "on") : null;
          });
          const wrong = await v.view.switchGroup(ID, action, "c8");
          await v.view.switchGroup(ID, action, "c7");
          return { early, wrong, before: before.includes('data-od-list-press="stop-and-switch"'), buttons,
            mark: drawer.mark?.[1].startsWith("Group g1a2b3c4d cannot take the card. An assembly outside the group holds it"),
            drawer: [drawer.on, drawer.seen, drawer.ways], writes: v.log.writes, reread: v.log.rereads };
        };
        const conflict = await run("stop-and-switch", ADMITS[0], [...heldBy, {cellId:"c8",name:"Other",cards:[1]}]);
        return { take: await run("take-and-switch"), stop: await run("stop-and-switch"),
          denied: await run("take-and-switch", {...ADMITS[1], cellId: "c7"}), conflict: [conflict.buttons, conflict.writes.length] };
     })()''',
     '''{"take":{"early":false,"wrong":false,"before":false,"buttons":["on","on"],"mark":true,"drawer":["false",false,false],
          "writes":[["/api/on-demand/group/switch",{"groupId":"g1a2b3c4d","on":true}],["/api/on-demand/group/add",{"groupId":"g1a2b3c4d","cellId":"c7","switchOn":true}]],"reread":1},
        "stop":{"early":false,"wrong":false,"before":false,"buttons":["on","on"],"mark":true,"drawer":["false",false,false],
          "writes":[["/api/on-demand/group/switch",{"groupId":"g1a2b3c4d","on":true}],["/api/on-demand/group/switch",{"groupId":"g1a2b3c4d","on":true,"stopCellId":"c7"}]],"reread":1},
        "denied":{"early":false,"wrong":false,"before":false,"buttons":["disabled","on"],"mark":true,"drawer":["false",false,false],
          "writes":[["/api/on-demand/group/switch",{"groupId":"g1a2b3c4d","on":true}]],"reread":0},
        "conflict":[[null,null],1]}''',
     "после onDemandCardsHeld переключатель остаётся выключенным, отказ говорит знак «!», а два выхода рисует не ящик, а тот, кто их спросит у списка (#737, #754); "
     "каждый выход пишет один запрос с нужным полем; другой держатель, запрет admits и несколько держателей блокируют неверное действие"),

    ("stop_refusal_uses_key_and_rereads_fleet", '',
     '''await (async () => {
        const v = viewOf({ shown: [group({ on: false, heldBy, admits: ADMITS })] });
        v.view.write = async () => {
          v.log.writes.push("switch");
          if (v.log.writes.length === 1) throw heldError();
          throw Object.assign(new Error("raw 502"), { data: { key: "onDemandStopFailed", params: { cell: "c7", group: ID, error: "offline" } } });
        };
        await v.view.switchGroup(ID);
        await v.view.switchGroup(ID, "stop-and-switch", "c7");
        const { mark, on } = switchOf(v.view.list(NODE));
        return [mark, v.view.switchRefusal(ID) === mark[1], on, v.log.rereads];
     })()''',
     json.dumps([["!"] + ["c7 did not stop (offline). The state of group g1a2b3c4d did not change."] * 2, True, "false", 1]),
     "ошибка остановки локализована тремя полями ответа; отказ оставляет переключатель в прежнем состоянии, полосы перечитываются"),

    # #737 remark 10: the two lines that repeated the drag left the menu of the group, with the list they opened.
    ("group_menu_is_two_lines", '',
     r'''await (async () => {
        const beside = group({ id: "g2", cards: [0], cells: [cell("c5", "Other")] });
        const candidates = group({ admits: ADMITS, transfers: [{ cellId: "c5", fromGroupId: "g2", may: true }] });
        const lists = {
          off: listOf([group({ on: false })]), empty: listOf([group({ cells: [], on: false })]), unknown: listOf([group({ on: undefined })]),
          candidates: listOf([candidates, beside]), second: listOf([beside, group()]), refused: listOf([group()], { switchRefusal: () => HELD() }),
          figures: listOf([group()], { panels: new Set([ID]) }), open: listOf([candidates, beside], { openMenu: ID }),
          carried: listOf([candidates, beside], { carry: new OnDemandCarry({ cellId: "c7" }) }),
        };
        const on = menuOf(listOf([group()]));
        const shownIn = (list) => headOf(list).html.match(/aria-expanded="(true|false)"[^>]*>(?:(?!<div).)*<div class="ui-menu-list"[^>]*?( hidden)?>/)?.slice(1).map((word) => word?.trim() ?? "");
        const words = [];
        for (const lang of ["en", "zh", "es", "de", "ru", "ar"]) { await I.setLang(lang); words.push(menuOf(listOf([group()])).map(([, said]) => said).filter(Boolean)); }
        await I.setLang("en");
        return { on, differ: Object.keys(lists).filter((name) => JSON.stringify(menuOf(lists[name])) !== JSON.stringify(on)),
          busy: menuOf(listOf([group()], { busy: new Set([OnDemandList.groupKey(ID)]) })), shut: shownIn(listOf([group()])), open: shownIn(lists.open),
          viewer: menuOf(listOf([candidates], { admin: false })), broken: menuOf(listOf([{ id: ID, hostId: "hotel", unreadable: "does not read" }])),
          two: words.every((pair) => pair.length === 2), ru: words[4] };
     })()''',
     '''{"on": [["menuitem", "Slice and wait…", "figures", false], ["separator", "", "", false], ["menuitem", "Delete the group…", "delete", false]],
        "differ": [], "busy": [["menuitem", "Slice and wait…", "figures", true], ["separator", "", "", false], ["menuitem", "Delete the group…", "delete", true]],
        "shut": ["false", "hidden"], "open": ["true", ""], "viewer": null, "broken": null, "two": true, "ru": ["Отрезок и ожидание…", "Удалить группу…"]}''',
     "#737, замечание 10: в меню «…» группы 2 строки и черта между ними: «Отрезок и ожидание…» и «Удалить группу…». Так у включённой, выключенной, пустой группы, при "
     "неизвестном состоянии, у второй группы машины, при отказе переключателю, при открытой панели, во время переноса и когда сборок для переноса много; открытое меню "
     "остаётся открытым при перерисовке. Идёт запись — обе строки закрыты. negative: у зрителя и у нечитаемой группы меню нет"),

    # At the list's lower edge the opened menu comes up under the pointer (machine-builds-panel.js), so a double press on «…» ends on one of its lines.
    ("double_press_presses_no_line", '',
     r'''await (async () => {
        const at = (press, detail, inMenu) => ({ detail, target: { closest: (sel) => (sel !== "[data-od-list-press]" ? null
          : { dataset: { odListPress: press, odListGroup: ID }, closest: (own) => (inMenu && own === ".ui-menu-list" ? {} : null) }) } });
        const tried = async (...events) => {
          const { view, log } = viewOf({ ask: false });
          for (const event of events) await view.click(event);
          return [log.asks.length, view.panels.has(ID)];
        };
        return { second: [await tried(at("delete", 2, true)), await tried(at("figures", 2, true))],
          first: [await tried(at("delete", 1, true)), await tried(at("figures", 1, true))],
          keyboard: await tried(at("delete", 0, true)), twice: await tried(at("figures", 1, true), at("figures", 2, true)),
          outside: await tried(at("figures", 1, true), at("cancel", 2, false)) };
     })()''',
     '''{"second": [[0, false], [0, false]], "first": [[1, false], [0, true]], "keyboard": [1, false], "twice": [0, true], "outside": [0, false]}''',
     "#737, замечание 10: двойное нажатие на «…» нижней группы не нажимает строку, которую список подвёл под указатель: ни вопроса об удалении, ни панели; "
     "negative: первое нажатие строки и нажатие с клавиатуры работают, второе нажатие вне меню тоже"),

    ("presses_drawn_are_presses_handled", '',
     r'''await (async () => {
        const v = viewOf({ shown: [group({ admits: ADMITS, heldBy, joining: [join("c5", "looking")] })] });
        v.view.panels.add(ID);
        await dragTo(v.view, "c8", "in");
        const list = v.view.list(NODE), [one] = list.groups;
        const html = itemsOf(list).map((item) => item.html || "").join("") + list.recover(one, one.onlyHolder, false);
        const drawn = new Set([...html.matchAll(/ data-od-list-press="([\w-]+)"/g)].map(([, press]) => press));
        return [[...drawn].sort(), Object.keys(OnDemandView.LIST_PRESSES).sort()];
     })()''',
     json.dumps([["add", "cancel", "delete", "dismiss-drop", "end-join", "figures", "stop-and-switch", "switch", "take-and-switch"]] * 2),
     "#737, замечание 10: таблица нажатий списка держит ровно те, что где-то нарисованы: пять нажатий меню переноса ушли вместе со строками; "
     "negative: нет ни кнопки без обработчика, ни обработчика без кнопки"),

    ("drag_question_names_the_copy", '',
     r'''await (async () => {
        const shown = group({ cells: [cell("c1", "Same"), cell("c2", "Same"), cell("c3", "c3")],
          admits: [{ cellId: "c4", may: true, name: "Same" }, { cellId: "c5", may: true }, { cellId: "c6", may: false, name: "Same", error: "No slot" }] });
        const run = (way) => async (cellId) => {
          const { view, log } = viewOf({ shown: [shown], ask: false });
          view.name = (id) => (id === "c4" ? "A&B · Q4" : "");
          await dragTo(view, cellId, way);
          return log.asks.length ? log.asks[0].split("\n")[0] : view.drop.refusal.words;
        };
        return [await Promise.all(["c4", "c5", "c6"].map(run("in"))), await Promise.all(["c1", "c2", "c3"].map(run("out")))];
     })()''',
     '''[["A&B · Q4 · c4", "c5", "The assembly did not join the group: No slot"], ["Same · c1", "Same · c2", "c3"]]''',
     "из одинаковых сборок вопрос называет ту, что несли: имя и номер в обе стороны, один номер без повтора при отсутствии имени; "
     "запрещённую вопрос не называет, причина стоит под заголовком группы"),

    ("drag_says_one_reason_over_the_group_and_after", '',
     r'''await (async () => {
        const v = viewOf({ shown: [group({ admits: ADMITS })], fail: Object.assign(new Error("shelf said <full>"), { data: { error: "shelf said <full>" } }) });
        const run = async (cellId) => {
          v.view.drop.take(cellId, { group: "bench" });
          const over = v.view.drop.carry.inWords(v.view.listGroup(ID));
          await dragTo(v.view, cellId, "in");
          const notice = headOf(v.view.list(NODE)).html.match(/<div class="on-demand-drop-notice" role="alert">.*?<span>([^<]*)<\/span><\/div>/)?.[1];
          return [over, notice, v.log.writes.length];
        };
        return { cards: await run("c8"), foreign: await run("c9"), unsaid: await run("c5"), failed: await run("c7"), reads: [v.log.refreshes, v.log.rereads] };
     })()''',
     '''{"cards": ["Not here: this assembly runs on GPU 0, 1, and the group holds GPU 1",
                  "The assembly did not join the group: this assembly runs on GPU 0, 1, and the group holds GPU 1", 0],
        "foreign": ["Not here: c9 is an assembly of india, the group is on hotel", "The assembly did not join the group: c9 is an assembly of india, the group is on hotel", 0],
        "unsaid": ["Not here: The controller did not report which assemblies can move.", "The controller did not report which assemblies can move.", 0],
        "failed": ["After confirmation the assembly joins the GPU 1 group. If there is room on the card, the enabled group may start the assembly automatically.",
                   "The assembly did not join the group: shelf said &lt;full&gt;", 1], "reads": [2, 0]}''',
     "причину, которую прежде говорила строка меню, говорит перетаскивание: одну и ту же над группой и под её заголовком после броска, словами страницы по ключу или "
     "фразой контроллера; запрещённую и неизвестную не пишут; отказ после записи стоит там же, разметка экранирована, запрос один"),

    ("second_drag_waits_for_the_first", '',
     r'''await (async () => {
        const v = viewOf({ shown: [group({ admits: ADMITS }), group({ id: "g2", cards: [0], cells: [cell("c5", "Other")], admits: ADMITS })] });
        const answers = [];
        v.view.ask = (words) => new Promise((done) => { v.log.asks.push(words); answers.push(done); });
        let release;
        v.log.gate = new Promise((done) => { release = done; });
        // The same assembly once more and to another group, and another assembly out of the group the first one goes to.
        const more = async () => [await dragTo(v.view, "c7", "in"), await dragTo(v.view, "c7", "in", { groupId: "g2" }), await dragTo(v.view, "c3", "out"),
                                  v.log.asks.length, v.log.writes.length, v.view.drop.refusal?.words];
        const first = dragTo(v.view, "c7", "in");
        await settle();
        const asking = await more();
        answers[0](true); await settle();
        const writing = await more();
        release();
        const took = await first;
        const next = dragTo(v.view, "c7", "in"); await settle();
        const again = v.log.asks.length;
        answers.at(-1)(false);
        return { asking, writing, took, again, next: await next, writes: v.log.writes.length, locks: [v.view.drop.pending.size, v.view.listBusy.size] };
     })()''',
     '''{"asking": [false, false, false, 1, 0, "Assembly c3 cannot be moved yet. Refresh the group list."], "writing": [false, false, false, 1, 1, "Assembly c3 cannot be moved yet. Refresh the group list."], "took": true, "again": 2, "next": false, "writes": 1, "locks": [0, 0]}''',
     "пока первый перенос спрашивает и пока он на проводе, второе перетаскивание той же сборки — в ту же группу и в другую — и другая сборка из занятой группы не дают ни "
     "вопроса, ни записи; первый закончился — следующий снова спрашивает; отказ на вопрос снимает замок"),

    ("dismissed_refusal_leaves_the_keyboard_on_the_menu", '',
     r'''await (async () => {
        const { view, log } = viewOf({ shown: [group({ id: "g2", cards: [0], cells: [] }), group({ admits: ADMITS })] });
        const focused = [];
        const menus = ["g2", ID].map((tId) => ({ dataset: { tId }, querySelector: (sel) => (sel === "[data-ui-menu-toggle]" ? { focus: opts => focused.push([tId,opts?.preventScroll]) } : null) }));
        view.doc.querySelectorAll = (sel) => (sel === '[data-t="on-demand-list-menu"]' ? menus : []);
        const noticed = () => groupHtml(view.list(NODE)).includes("on-demand-drop-notice");
        await dragTo(view, "c8", "in");
        const before = noticed();
        view.doc.activeElement = { blur: () => { view.doc.activeElement = null; } };
        view.redraw = () => focused.push("drawn");
        view.click(pressGroup("dismiss-drop"));
        return [before, noticed(), focused, log.writes.length];
     })()''',
     '''[true, false, [["g1a2b3c4d",true], "drawn"], 0]''',
     "крестик у отказа убирает его и ставит клавиатуру на «…» той же группы, а не соседней, и до перерисовки: после неё ящик увёл бы её на свой язычок"),
]


def main():
    # topology-activity.js drags the whole board's rendering in; the view hangs on its
    # ACTIVITY_SEEN set only, a stub's value here.
    code = js_run("js on-demand list", "_js_on_demand_list_probe.mjs", PREAMBLE, PINS, "topology-activity")
    if code == 0:
        print(f"js on-demand list OK: настоящие модули в node, {len(PINS)} пинов групп в списке у полос значениями — строки, разделы, нажатия")
    return code


if __name__ == "__main__":
    sys.exit(main())
