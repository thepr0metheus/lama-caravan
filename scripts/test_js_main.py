#!/usr/bin/env python3
"""Snapshot of static/js/main.js — the board's and the standalone Routing's entry point.

The module is a single DOMContentLoaded handler with two branches. The
snapshot intercepts it at import time and fires it itself; neighbors are
stubs recording their calls, so what's pinned is loading ORDER and WHAT gets
bound, not what the neighbors do. The board: language before the first
render, theme, onboarding, the language-change hook = renderAll, the user
chip (GET /api/auth/me — the chip appears only with sign-in enabled), header
and modal buttons, Escape closes confirm, resize/scroll redraw cables
through rAF only on the board view; the click delegate (cloud); focusout
resets the delayed render after 60ms; the loader hides
once the board is populated, or after 15s; a loadState failure hides the
loader, sets the error state, shows a toast; after loading — stats/pricing/
route errors and their intervals. Routing has its own language hook,
board monitor, ready.

The DOM is auto-created elements by id (index.html has all of them; the
deliberately-missing ones are listed), selector dicts, a timer queue advanced
by hand, rAF is synchronous. The controller's own cell editor and the classic
single-server form went with the controller's own cells in step 6.9; the pins
that watched their bindings now say that nothing binds them any more.

The plan's Start saves a cell as the board reads it (build-values.js
PlannedBuild, #651 step 5): the aliases' answer of the stand-in caravan has no
engine ID, so a cell of the pins keeps its config alone; the start of a build
on values, and its refusals, have a pin of their own.

Run: python3 scripts/test_js_main.py
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(Path(__file__).resolve().parent))
from _node import find_node, node_search_paths, probe_args  # noqa: E402
from _js_pins import emit  # noqa: E402

STUBS = ("dialogs,dialog-llamas,cables,charts,cloud,command-preview,form,llama-edit,memory,model-meta,"
         "onboarding-tours,polling,topology-activity,remote-cells,routers,topology-dnd,topology-render,"
         "usage-stats,history,favorites,config-locator,onboarding,models-page,system-page,topology-nodes,topology-modals,topology-proxies,"
         "scout-add,launch-config,board-heads")

PREAMBLE = r"""
import "./_js_globals.mjs";
import { pathToFileURL } from "node:url";
const st = await import(pathToFileURL(process.env.JS_ROOT + "/state.js").href);
const bv = await import(pathToFileURL(process.env.JS_ROOT + "/build-values.js").href);
// The aliases of a caravan with no engine ID (GET /api/aliases): a build there keeps its config alone (PlannedBuild).
const NO_IDS = { ok: true, groups: [], aliases: [], roles: [], engineIds: [], unread: 0 };
// The same caravan with llama.cpp's one engine ID: the launch built under the map is put on an engine ID (issue #720), its card the
// builder's to hold — read before the builder is drawn, and answered so again.
const E1_ONLY = { ...NO_IDS, engineIds: [{ number: "E1", engine: "llama-server" }] };
const onValues = () => {
  const data = { ...E1_ONLY, engineIds:[{...E1_ONLY.engineIds[0],fromCommands:true}],
    groups:[{id:"g",label:"G"}], roles:[{id:"primary-gpu",holder:"laid"}],
    aliases:[{id:"laid",name:"Main",group:"g",place:1,template:{type:"number",integer:true,min:0},
      commands:{E1:{words:["--main-gpu","{v}"]}}}] };
  bv.AliasCatalogReader.PAGE.data = globalThis.__fetchReply["/api/aliases"] = data;
  return bv.BuildAliasValues.onPage("E1","llama-server",data);
};
const onE1 = () => { bv.AliasCatalogReader.PAGE.data = E1_ONLY; globalThis.__fetchReply["/api/aliases"] = E1_ONLY; };
st.setState({ config: {} }); st.setTopology({ proxies: [], clients: [], routers: [], assignments: {} });
let now = 0; const timers = []; let tid = 0;
globalThis.setTimeout = (fn, ms) => { timers.push({ id: ++tid, at: now + (Number(ms) || 0), fn, every: 0 }); return tid; };
globalThis.setInterval = (fn, ms) => { timers.push({ id: ++tid, at: now + (Number(ms) || 1), fn, every: Number(ms) || 1 }); return tid; };
globalThis.clearTimeout = globalThis.clearInterval = (id) => { const i = timers.findIndex((t) => t.id === id); if (i >= 0) timers.splice(i, 1); };
const tick = (ms) => { const until = now + ms; for (;;) { const due = timers.filter((t) => t.at <= until).sort((a, b) => a.at - b.at)[0]; if (!due) break; now = due.at; if (due.every) due.at += due.every; else timers.splice(timers.indexOf(due), 1); due.fn(); } now = until; };
Date.now = () => 1_700_000_000_000 + now;
globalThis.requestAnimationFrame = (fn) => { fn(); return 0; };
globalThis.ResizeObserver = class { constructor(cb) { this.cb = cb; globalThis.__ro = this; } observe(el) { this.target = el; } };
const cls = () => { const s = new Set(); return { add: (...c) => c.forEach((x) => s.add(x)), remove: (...c) => c.forEach((x) => s.delete(x)), toggle: (c, on) => (on ? s.add(c) : s.delete(c)), has: (c) => s.has(c) } };
const mkEl = (id) => ({ id, textContent: "", innerHTML: "", value: "", hidden: true, tabIndex: 0, attrs: {}, dataset: {}, classList: cls(), listeners: {}, children: [], addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); }, setAttribute(k, v) { this.attrs[k] = v; }, hasAttribute(k) { return k in this.attrs; }, contains: () => false, closest: () => null });
// Элементы по id создаются по требованию (в index.html они есть все); отсутствующие — в списке __missing.
globalThis.__missing = new Set(); globalThis.__els = {};
document.getElementById = (id) => (globalThis.__missing.has(id) ? null : (globalThis.__els[id] ||= mkEl(id)));
globalThis.__q = {}; document.querySelector = (sel) => (Object.prototype.hasOwnProperty.call(globalThis.__q, sel) ? globalThis.__q[sel] : null);
globalThis.__qa = {}; document.querySelectorAll = (sel) => globalThis.__qa[sel] || [];
const docListeners = {}; document.addEventListener = (t, fn, opts) => { (docListeners[t] ||= []).push({ fn, capture: opts === true || !!opts?.capture }); };
const winListeners = {}; globalThis.addEventListener = (t, fn) => { (winListeners[t] ||= []).push(fn); };
document.body = { appendChild() {}, dataset: {}, attrs: {}, setAttribute(k, v) { this.attrs[k] = v; } };
globalThis.__plHide = () => { globalThis.__hidden += 1; }; globalThis.__hidden = 0;
globalThis.__seen = new Set();   // on-demand-view.js listens on ACTIVITY_SEEN to update the group list.
globalThis.__stubValues = { "topology-render.activeView": "topology", "polling.LIVE_REFRESH_MS": 1500,
  "topology-activity.ACTIVITY_SEEN": globalThis.__seen,
  "polling.CHECKOUT_CHIP": { bind: (doc, win) => { globalThis.__calls.push(["CHECKOUT_CHIP.bind", doc === document, win === globalThis]); } },
  "board-heads.COLUMN_HEADS": { follow: (body) => { globalThis.__calls.push(["COLUMN_HEADS.follow", body?.id ?? null]); } } };
globalThis.__calls = []; const rec = (name, ret) => (...a) => { globalThis.__calls.push([name, ...a.map((x) => (x && typeof x === "object" && !Array.isArray(x)) ? (x.id ?? x.routerId ?? "obj") : (typeof x === "function" ? "fn" : x))]); return ret; };
const setv = (key, v) => globalThis.__stubSetters[key](v);
const arec = (name, ret) => async (...a) => { globalThis.__calls.push([name, ...a.map((x) => (typeof x === "function" ? "fn" : x))]); return ret; };
await import(pathToFileURL(process.env.JS_ROOT + "/main.js").href);
const boot = docListeners.DOMContentLoaded[0].fn;
const names = () => globalThis.__calls.map((c) => c[0]);
const calls = () => globalThis.__fetchCalls.map((c) => c.path);
const E = (id) => document.getElementById(id);
const fire = (id, type, ev = {}) => (E(id).listeners[type] || []).forEach((l) => l(ev));
const docFire = (type, ev = {}) => (docListeners[type] || []).forEach((l) => l.fn(ev));
const settle = async () => { for (let i = 0; i < 4; i++) await new Promise((r) => setImmediate(r)); };
const reset = () => { st.setState({ config: {} }); st.setTopology({ proxies: [], clients: [], routers: [{ id: "router:default", outputs: [] }, { id: "router:b", outputs: [] }], assignments: {} }); st.ui.pendingConfirm = null; st.ui.latestSystemMonitor = null;
  timers.length = 0; now = 0; globalThis.__hidden = 0; globalThis.__els = {}; globalThis.__missing = new Set(); globalThis.__q = {}; globalThis.__qa = {}; globalThis.__calls = []; delete globalThis.ROUTER_STANDALONE; globalThis.location = { pathname: "/board", search: "", hash: "", href: "http://ctl/board" }; globalThis.window = globalThis;
  for (const k of Object.keys(docListeners)) if (k !== "DOMContentLoaded") delete docListeners[k]; for (const k of Object.keys(winListeners)) delete winListeners[k];
  document.body.dataset = {}; setv("topology-render.activeView", "topology");
  globalThis.__fetchCalls.length = 0; globalThis.__fetchReply = { "/api/auth/me": { enabled: false }, "/api/aliases": NO_IDS };
  bv.AliasCatalogReader.PAGE.data = null; bv.AliasCatalogReader.PAGE.asking = null;
  st.ui.latestOnDemand = {answer: {groups: []}};
  globalThis.__stubReturns = {
    "form.modelsByPath": () => new Map(),   // a library with no model in it
    "polling.refreshOnDemand": async () => true,
    "dialog-llamas.initDialogLlamas": rec("initDialogLlamas"), "i18n.initLanguage": arec("initLanguage", "en"), "onboarding-tours.initOnboarding": rec("initOnboarding"),
    "scout-add.mountScoutAdd": rec("mountScoutAdd"), "topology-nodes.openIncidentsModal": rec("openIncidentsModal"),
    // The machine as its page reads it (topology-nodes.js machinePageView, issue #124): with no stop under way, the reading itself.
    "topology-nodes.machinePageView": (n) => n,
    "polling.loadState": arec("loadState"), "polling.bindMonitorDrawer": rec("bindMonitorDrawer"), "polling.startTopologyMonitor": rec("startTopologyMonitor"), "polling.scheduleLiveRefresh": (...a) => { globalThis.__liveBeat = a; rec("scheduleLiveRefresh")(...a); }, "polling.refreshRoutingState": rec("refreshRoutingState"),
    "topology-render.renderAll": rec("renderAll"), "topology-render.renderTopology": rec("renderTopology"), "topology-render.applyTopologyUpdate": rec("applyTopologyUpdate"), "topology-render.setActiveView": rec("setActiveView"), "topology-render.refreshTopology": arec("refreshTopology"), "topology-render.flushPendingTopologyRender": rec("flushPendingTopologyRender"),
    "model-meta.fetchProxyDailyStats": arec("fetchProxyDailyStats"), "topology-activity.refreshRouteErrBadges": arec("refreshRouteErrBadges"),
    "cables.drawTopologyCables": rec("drawTopologyCables"),
    "llama-edit.closeConfirmModal": rec("closeConfirmModal"),
    "llama-edit.runnerRegistry": () => [{ id: "llama-server", roleFields: { context: ["CTX_SIZE"], "primary-gpu": ["MAIN_GPU"] } }],
    "remote-cells.submitRemoteLlamaStart": arec("submitRemoteLlamaStart"),
    "usage-stats.openUsageStatsModal": rec("openUsageStatsModal"), "charts.systemSamples": () => [{ t: 1 }], "charts.drawTopologyServerStats": rec("drawTopologyServerStats"),
  };
  globalThis.__routerAt = null; };
reset();
const bootBoard = async () => { await boot(); await settle(); };
// The board stub does not draw the rack. Mount its real train and answer its HTTP request.
const mountDraft = async (b, node, refusal = false) => {
  const panel = {querySelectorAll:()=>[]};
  const root = {querySelector:s=>s==="[data-machine-train]"?panel:null,querySelectorAll:()=>[]};
  const evict=b.plan.evict.length>0;
  node.gpus[0].memoryFreeMiB=evict?512:24576;
  node.gpus[0].memoryUsedMiB=24576-node.gpus[0].memoryFreeMiB;
  const filled = await b.train.config(b.trainLaunch());
  const {config,values,engineId}=filled.build.laid(b.plan.fields);
  if(!engineId) throw Error("missing engine on launch");
  // A drop names its place, and the controller lays the model there; a plan of no place is asked by its fields (#753).
  const placement = b.plan.destination ? {kind:"model",cards:[Number(b.plan.destination)]} : undefined;
  const asked=filled.build.laid(placement ? {} : b.plan.fields);
  globalThis.__fetchReply["/api/cell-ram-plan"]=refusal ? {__status:400,error:"plan missing parts"} :
    {parts:[],train:{config:{...config,trainLayout:{}},values:values??{},engineId,layout:{cards:[0],primary:0},
      ramShortGiB:0,memory:{ramWeightsBytes:0,cards:[{card:0,totalBytes:2**30,freeMiB:evict?1536:24576,shortGiB:0}]}}};
  await b.train.mountBuild(b,root);
  const sent=JSON.parse(globalThis.__fetchCalls.filter(c=>c.path.endsWith("/cell-ram-plan")).at(-1).body);
  if(evict && JSON.stringify(sent.evict)!==JSON.stringify([{cellId:"c8b5409a1",pid:21}])) throw Error("wrong occupant");
  if(sent.cellId || !sent.train || sent.engineId!==engineId || JSON.stringify(sent.config)!==JSON.stringify(asked.config)
    || JSON.stringify(sent.values)!==JSON.stringify(asked.values??undefined) || JSON.stringify(sent.placement)!==JSON.stringify(placement)) throw Error("wrong draft request");
};
const out = {};
"""

PINS = [
    # Issue #84: the beat read the header's checkout chip every 1.5 s; it is read when the page comes back into view (polling.js CheckoutChip).
    ("board_reads_the_checkout_chip_on_return", '',
     'await (async () => { await bootBoard(); const board = globalThis.__calls.filter((c) => c[0] === "CHECKOUT_CHIP.bind"); reset();'
     ' globalThis.ROUTER_STANDALONE = true; await bootBoard(); return [board, globalThis.__calls.filter((c) => c[0] === "CHECKOUT_CHIP.bind")]; })()',
     '[[["CHECKOUT_CHIP.bind",true,true]],[]]',
     "доска вешает чтение чипа ветки на возврат к странице — один раз, на документ и окно (issue #84: такт читал его каждые 1,5 с); "
     "negative: Маршрутизация его не вешает — своего состояния у неё нет, её шапка говорит сборку из /health"),
    # 2026-10-12: the pools left the main board for Routing, and so did the list that ordered them.
    ("board_binds_no_pool_list",
     '',
     'await (async () => { await bootBoard(); const el = E("boardServerCards"); return [Object.keys(el.listeners), el.dataset.serverOrderBound || ""]; })()',
     '[[],""]',
     "negative: на главной доске нет списка пулов — и ничего не вешается на его место (пулы в Маршрутизации, 2026-10-12)"),
    ("disk_reads_the_saved_engine_id", '',
     'await (async () => { const at = name => import(pathToFileURL(process.env.JS_ROOT + "/" + name + ".js").href);'
     ' const {BOARD_VIEW} = await at("board-view"), {MACHINE_BUILD:b} = await at("machine-build"), {DiskActions} = await at("disk-actions");'
     ' BOARD_VIEW.machine = "box"; await bootBoard();'
     ' const server = {cellId:"c8b5409a1",engineId:"E8",slotConfig:{RUNNER:"sample",WEIGHT:"A/Q4.gguf",MODEL_FILE:"wrong"}};'
     ' globalThis.__stubReturns["topology-render.machinePageNode"] = () => ({id:"box", servers:[server]});'
     ' bv.AliasCatalogReader.PAGE.data = {engineIds:[{engine:"sample",number:"E8",ownLine:{modelField:"WEIGHT"}}]};'
     ' b.inspected = server.cellId; const source = () => DiskActions.page.deps.source("box");'
     ' try { const saved = source(); server.engineId = "E9"; return [saved.file, saved.runner?.modelFiles, !!source().file]; }'
     ' finally { BOARD_VIEW.machine = null; b.inspected = ""; } })()',
     '["A/Q4.gguf",["WEIGHT"],false]',
     "#772: Disk uses the model field of the saved ID’s own line, never another ID or an unrelated file"),
    # Issue #746: the wires of the talk are the entry's own. The talk's tests bind it themselves, so a wire lost here is seen by this pin alone.
    ("board_talk_asks_the_group", '',
     'await (async () => { const at = (name) => import(pathToFileURL(process.env.JS_ROOT + "/" + name).href); const asked = [];'
     ' const { CELL_CHAT } = await at("cell-chat.js"), { ON_DEMAND } = await at("on-demand-view.js"), { MACHINE_BUILD } = await at("machine-build.js");'
     ' ON_DEMAND.talk = (id) => `talk of ${id}`; ON_DEMAND.startHtml = (id) => `start of ${id}`;'
     ' try { await bootBoard(); globalThis.__stubReturns["polling.refreshOnDemand"] = async (...a) => { asked.push(a); return true; };'
     ' await CELL_CHAT.refresh(); return [CELL_CHAT.talk("c2"), asked, MACHINE_BUILD.startWords("c2")]; }'
     ' finally { delete ON_DEMAND.talk; delete ON_DEMAND.startHtml; } })()',
     '["talk of c2",[[true]],"start of c2"]',
     "issue #746: вход доски связывает разговор с группой по запросу: о сборке отвечает группа, после отправки, отмены и отказа группы читаются "
     "заново и сразу, слова о запуске над разговором — тоже её"),
    # Issue #653: a row of the drawer «Builds» says what the build's runs held and the limit it will start under. A press of «Forget peak» and a limit
    # asked under the pointer are no reading of the fleet, so the entry has the page write its rows again itself.
    ("a_forgotten_peak_leaves_the_drawer_at_once",
     'const box = { id: "box", servers: [{ cellId: "c8b5409a1", peak: { state: "measured", checked: false, warn: false, ram: { mib: 41141, at: 1 }, cards: null } }] }, drawn = [];',
     'await (async () => { await bootBoard(); globalThis.__stubReturns["topology-render.machinePageNode"] = () => box;'
     ' globalThis.__stubReturns["topology-render.patchMachinePage"] = () => { drawn.push([box.servers[0].peak.state, box.servers[0].peak.ram]); };'
     ' const press = async (reply, cellId) => { globalThis.__fetchReply["/api/topology/server-cell/forget-peak"] = reply;'
     '   docFire("click", { target: { closest: (sel) => (sel === "[data-machine-peak-forget]" ? { dataset: { machinePeakForget: cellId } } : null) }, preventDefault() {} }); await settle(); return drawn.length; };'
     ' return [await press({ __status: 500, error: "busy" }, "c8b5409a1"), await press({ ok: true }, "c8b5409a1"), await press({ ok: true }, "cnowhere1"), drawn]; })()',
     '[0,1,1,[["unmeasured",null]]]',
     "«Forget peak» writes the rows of the drawer again at once, after the page's own record forgot the figure; negative: a refusal and a build the page does not hold write nothing"),
    ("a_limit_is_asked_under_the_pointer_and_said_at_once", '',
     'await (async () => { const od = await import(pathToFileURL(process.env.JS_ROOT + "/on-demand-view.js").href); od.ON_DEMAND._ceilings = null; await bootBoard();'
     ' globalThis.__stubReturns["topology-render.machinePageNode"] = () => ({ id: "box", platform: "linux", servers: [{ cellId: "c8b5409a1", slotConfig: { MODEL_FILE: "z.gguf" } }] });'
     ' globalThis.__stubReturns["topology-render.patchMachinePage"] = rec("patchMachinePage"); globalThis.__fetchReply["/api/cell-ram-plan"] = { ok: true, ram: null };'
     ' const count = () => [calls().filter((path) => path.endsWith("/cell-ram-plan")).length, names().filter((name) => name === "patchMachinePage").length];'
     ' const come = async (type) => { docFire(type, { target: { closest: (sel) => (sel === "[data-build-ask-limit]" ? { dataset: { buildId: "c8b5409a1" } } : null) } });'
     '   for (let i = 0; i < 4; i++) { tick(500); await settle(); } return count(); };'
     ' const before = count(); return [before, await come("mouseover"), await come("focusin")]; })()',
     '[[0,0],[1,1],[1,1]]',
     "the pointer over a build's row asks its RAM limit once, and the answer writes the page's rows again without a reading; the focus on the same row asks nothing more"),
    # 1.3.632: the machine's page chooses a cell on its map (machine-head.js, MachinePick): the entry binds the choice once, on the
    # document. Its flag is the module's, so the pin lets it bind again after the reset took the document's listeners.
    ("board_binds_the_map_choice", '',
     'await (async () => { const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href); mh.MACHINE_PICK.bound = false; mh.MACHINE_PICK.cellId = ""; await bootBoard();'
     ' docFire("click", { target: { closest: (sel) => (sel === "[data-machine-pick]" ? { dataset: { machinePick: "c22001" } } : null) }, preventDefault() {} });'
     ' const chosen = mh.MACHINE_PICK.cellId; mh.MACHINE_PICK.cellId = ""; return [chosen, mh.MACHINE_PICK.bound]; })()',
     '["c22001",true]',
     "вход доски привязывает выбор ячейки на карте страницы машины: щелчок по блоку выбирает её — по имени"),
    # Issue #747: the Model step of a machine's page has presses of its own — a text shown whole, a command copied, a name that travels under the
    # hand. The entry binds them on a machine's page and nowhere else: the main board has no such step.
    ("machine_page_binds_the_model_step", '',
     'await (async () => { const { BOARD_VIEW } = await import(pathToFileURL(process.env.JS_ROOT + "/board-view.js").href); const { MODEL_TEXT } = await import(pathToFileURL(process.env.JS_ROOT + "/model-text.js").href);'
     ' const { PATH_LINE } = await import(pathToFileURL(process.env.JS_ROOT + "/launch-path-line.js").href); const none = { closest: () => null }, out = []; let met = 0; PATH_LINE.met = () => { met += 1; };'
     ' const more = { closest: (sel) => (sel === "[data-model-text-more]" ? { dataset: { modelTextMore: "Zeta" } } : null) };'
     ' for (const machine of ["box", null]) { reset(); BOARD_VIEW.machine = machine; MODEL_TEXT.whole.clear(); await bootBoard(); globalThis.__calls.length = met = 0;'
     '   docFire("click", { target: more }); docFire("pointerover", { target: none }); out.push([[...MODEL_TEXT.whole], names().filter((x) => x === "renderTopology").length, met]); }'
     ' MODEL_TEXT.whole.clear(); delete PATH_LINE.met; return out; })()',
     '[[["Zeta"],1,1],[[],0,0]]',
     "#747: страница машины слушает нажатия шага «Модель» — «Показать ещё» открывает текст и рисует страницу заново, имя узнаёт о мыши; на главной доске этого шага нет, и слушателей нет"),
    # Issue #152: a row of the list of models pressed takes the page to its model. The entry wires the list's `leave` to the launch block and the map:
    # the assembly the block showed is let go there, its choice on the rack with it, and a plan of it not carried out — a start under way keeps its plan.
    ("board_list_press_leaves_the_assembly", '',
     'await (async () => { const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href); const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);'
     ' const mm = await import(pathToFileURL(process.env.JS_ROOT + "/machine-models.js").href); const pl = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href);'
     ' mm.MACHINE_MODELS.bound = false; await bootBoard();'
     ' const draws = () => globalThis.__calls.filter((c) => c[0] === "renderTopology").length;'
     ' const press = (row, shown, chosen, planned, busy) => { mm.MACHINE_MODELS.picked = "Gemma"; mb.MACHINE_BUILD.inspected = shown; mh.MACHINE_PICK.cellId = chosen; pl.MACHINE_PLAN.clear();'
     '   pl.MACHINE_PLAN.set(planned, { how: "free", fields: { DEVICE: "CUDA0" } }); if (busy) pl.MACHINE_PLAN.begin(); const before = draws();'
     '   docFire("click", { target: { closest: (sel) => (sel === "[data-machine-model-choose]" ? { dataset: { machineModelChoose: row } } : null) }, preventDefault() {} });'
     '   const after = [mm.MACHINE_MODELS.picked, mb.MACHINE_BUILD.inspected, mh.MACHINE_PICK.cellId, pl.MACHINE_PLAN.on, draws() - before];'
     '   pl.MACHINE_PLAN.end(); pl.MACHINE_PLAN.clear(); mm.MACHINE_MODELS.picked = ""; mb.MACHINE_BUILD.inspected = ""; mh.MACHINE_PICK.cellId = ""; return after; };'
     ' return [press("Arete", "c22007", "c22007", "c22007", false), press("Arete", "c22007", "c22007", "c22007", true), press("Arete", "", "c22009", "c22009", false),'
     '         press("Gemma", "c22007", "c22007", "c22007", false), press("Gemma", "", "", "c22009", false)]; })()',
     '[["Arete","","",false,1],["Arete","","",true,1],["Arete","","c22009",true,1],["","","",false,1],["","","",true,1]]',
     "issue #152: строка списка моделей нажата — страница уходит к её модели: сборка, что показывал блок, отпущена и в блоке, и на стойке, "
     "её неприменённый план — с ней, и страница перерисована; issue #151: строка, что в рамке, нажата ещё раз — выбор снят как у "
     "переключателя, и с ним сборка на показе и её выбор на стойке, страница перерисована; negative: план, чей старт уже идёт, остаётся; "
     "выбранная ячейка, которую блок не показывал, не трогается (её отпустит, если надо, правило рисунка, issue #130)"),
    ("board_list_press_brings_the_path", '',
     'await (async () => { const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href); const mm = await import(pathToFileURL(process.env.JS_ROOT + "/machine-models.js").href);'
     ' mm.MACHINE_MODELS.bound = false; await bootBoard(); const seen = []; const draws = () => globalThis.__calls.filter((c) => c[0] === "renderTopology").length; const B = mb.MACHINE_BUILD; const before = draws();'
     ' B.bringPath = () => seen.push(draws() - before); mm.MACHINE_MODELS.picked = "";'
     ' const press = () => docFire("click", { target: { closest: (sel) => (sel === "[data-machine-model-choose]" ? { dataset: { machineModelChoose: "Arete" } } : null) }, preventDefault() {} });'
     ' press(); press(); delete B.bringPath; mm.MACHINE_MODELS.picked = ""; return seen; })()',
     '[1]',
     "issue #676: строка «Моделей» нажата — путь этой модели просят показать в окне, когда страница уже нарисована; negative: выбор снят второй раз — не просят"),
    # Issue #171: the same press, but the block showed a draft, not a cell — the draft is chosen on the rack under the builder's key, and
    # nothing let that choice go: a page with no model picked kept a cell chosen, empty today, a lie the moment a rule reads the choice.
    ("board_lets_go_of_the_draft_choice", '',
     'await (async () => { const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href); const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);'
     ' const mm = await import(pathToFileURL(process.env.JS_ROOT + "/machine-models.js").href); const pl = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href);'
     ' mm.MACHINE_MODELS.bound = false; await bootBoard();'
     ' const press = (chosen, planned) => { mm.MACHINE_MODELS.picked = "Gemma"; mb.MACHINE_BUILD.inspected = ""; mh.MACHINE_PICK.cellId = chosen; pl.MACHINE_PLAN.clear();'
     '   pl.MACHINE_PLAN.set(planned, { how: "free", fields: { DEVICE: "CUDA0" } });'
     '   docFire("click", { target: { closest: (sel) => (sel === "[data-machine-model-choose]" ? { dataset: { machineModelChoose: "Gemma" } } : null) }, preventDefault() {} });'
     '   const after = [mm.MACHINE_MODELS.picked, mh.MACHINE_PICK.cellId, pl.MACHINE_PLAN.on];'
     '   pl.MACHINE_PLAN.clear(); mm.MACHINE_MODELS.picked = ""; mh.MACHINE_PICK.cellId = ""; return after; };'
     ' return [press(mb.MachineBuild.KEY, mb.MachineBuild.KEY), press("c22009", "c22009")]; })()',
     '[["","",false],["","c22009",true]]',
     "issue #171: строка выбранной модели нажата ещё раз, а блок показывал черновик, — на странице ничего не выбрано: выбор черновика на "
     "стойке снят и его неприменённый план снят с ним; negative: выбор другой ячейки, которую блок не показывал, и её план не тронуты"),
    # 1.3.696: the plan's start as the board wires it. On the stand a refused start cleared the plan: the board's action said nothing back.
    ("board_plan_start_hears_the_action", '',
     'await (async () => { const pl = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href); const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href);'
     ' const node = { id: "box", cpu: { ram: { totalGb: 60, usedGb: 10 } }, gpus: [], servers: [{ cellId: "c22001", port: 22101, phase: "starting", slotConfig: { MODEL_FILE: "m.gguf" }, cacheModels: true }] };'
     ' const plan = pl.MACHINE_PLAN; const out = {};'
     ' const press = async (answer) => { await bootBoard(); plan.clear(); mh.MACHINE_PICK.cells = new Map([["c22001", { name: "m", modelWord: node.servers[0].slotConfig.MODEL_FILE, host: "box", fit: { how: "free", fields: {} } }]]); plan.set("c22001", { how: "free", fields: { DEVICE: "CUDA1" } });'
     '   let room = "none";'
     '   globalThis.__stubReturns["topology-render.machinePageNode"] = () => node; globalThis.__stubReturns["dialogs.appConfirm"] = async (_,opts) => opts.scene === "start" && !("from" in opts);'
     '   globalThis.__stubReturns["remote-cells.cellServiceAction"] = async (id, a) => { globalThis.__calls.push(["act", id, a]); room = plan.room; return answer; };'
     '   docFire("click", { target: { closest: (sel) => (sel === "[data-machine-plan-start]" ? {} : null) }, preventDefault() {} }); await settle(); await settle();'
     '   const r = { on: plan.on, busy: plan.busy, room: room === "none" ? "none" : (room?.id ?? null), acted: globalThis.__calls.filter((c) => c[0] === "act").map((c) => c.slice(1)),'
     '               saved: globalThis.__fetchCalls.filter((c) => c.path.endsWith("/save-config")).map((c) => JSON.parse(c.body)) }; reset(); return r; };'
     ' out.refused = await press(false); out.done = await press(true); plan.clear(); return out; })()',
     '{"refused":{"on":true,"busy":false,"room":"box","acted":[["c22001","start"]],"saved":[{"cellId":"c22001","config":{"MODEL_FILE":"m.gguf","DEVICE":"CUDA1"},"cacheModels":true}]},'
     '"done":{"on":false,"busy":false,"room":"box","acted":[["c22001","start"]],"saved":[{"cellId":"c22001","config":{"MODEL_FILE":"m.gguf","DEVICE":"CUDA1"},"cacheModels":true}]}}',
     "defect-history (1.3.695, стенд): вход доски: действие говорит, как прошло: отказ — план на месте, принято — снят; настройки сохранены до старта под именем ячейки, "
     "и её старт — по имени (ни машины, ни порта); пока запуск идёт, план рисуется на показанной машине"),
    # #651 step 5 (the coordinator's letter of 2026-12-13): the plan's Start saved a cell by its config alone, and the save made a build on values
    # over again out of its fields — a window of 16384 went back to the 8192 of its field. The board's Start now saves the build as it stands: its
    # values, the plan's role words placed in them; a role no alias holds is said before the question; a build of an engine that starts from alias
    # commands with no values, and any build while the aliases cannot be read, is refused in words before anything is asked, stopped or saved.
    ("board_plan_start_keeps_a_build_s_values", '',
     'await (async () => { const pl = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href); const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href);'
     ' const ALIASES = { ok: true, groups: [{ id: "g", label: "G" }], unread: 0, roles: [{ id: "context", holder: "u-window" }],'
     '   aliases: [{ id: "u-window", name: "u-window", group: "g", place: 1, template: { type: "number", integer: true, min: 0 }, commands: { E1: { words: ["--ctx-size", "{v}"] } } }],'
     '   engineIds: [{ number: "E1", engine: "llama-server", fromCommands: true }] };'
     ' const plan = pl.MACHINE_PLAN; const out = {};'
     ' const press = async (values, aliases = ALIASES, since = null) => { await bootBoard(); plan.clear();'
     '   const node = { id: "box", cpu: { ram: { totalGb: 60, usedGb: 10 } }, gpus: [], servers: [{ cellId: "c22001", engineId: "E1", phase: "stopped",'
     '     slotConfig: { MODEL_FILE: "m.gguf", CTX_SIZE: "8192" }, slotValues: values, cacheModels: true }] };'
     '   mh.MACHINE_PICK.cells = new Map([["c22001", { name: "m", modelWord: node.servers[0].slotConfig.MODEL_FILE, host: "box", fit: { how: "free", fields: {} } }]]);'
     '   plan.set("c22001", { how: "free", fields: { DEVICE: "CUDA1", MAIN_GPU: "1" } }, { target: "1" });'
     '   globalThis.__fetchReply["/api/aliases"] = aliases;'
     '   globalThis.__stubReturns["topology-render.machinePageNode"] = () => node;'
     '   globalThis.__stubReturns["dialogs.appConfirm"] = async (q) => { globalThis.__calls.push(["confirm", q]);'
     # Another hand saves the assembly while the operator is asked: the board's next reading has a record of its own (#750).
     '     if (since) node.servers[0] = { ...node.servers[0], slotValues: since }; return true; };'
     '   globalThis.__stubReturns["remote-cells.cellServiceAction"] = async (id, a) => { globalThis.__calls.push(["act", id, a]); if (a === "start") node.servers[0].phase = "starting"; return true; };'
     '   docFire("click", { target: { closest: (sel) => (sel === "[data-machine-plan-start]" ? {} : null) }, preventDefault() {} }); await settle(); await settle();'
     '   const r = { saved: globalThis.__fetchCalls.filter((c) => c.path.endsWith("/save-config")).map((c) => JSON.parse(c.body)),'
     '               asked: globalThis.__calls.filter((c) => c[0] === "confirm").map((c) => c[1]), acted: globalThis.__calls.filter((c) => c[0] === "act").map((c) => c.slice(1)),'
     '               told: E("toast").textContent, on: plan.on };'
     '   if (since) r.order = names().filter((x) => ["confirm", "refreshTopology", "act"].includes(x)).slice(0, 3);'
     '   reset(); return r; };'
     ' out.values = await press({ "u-window": "16384" }); out.since = await press({ "u-window": "16384" }, ALIASES, { "u-window": "32768" }); out.fields = await press(null); out.unread = await press({ "u-window": "16384" }, { __status: 500, error: "down" });'
     ' plan.clear(); return out; })()',
     '{"values":{"saved":[{"cellId":"c22001","config":{"MODEL_FILE":"m.gguf","CTX_SIZE":"8192","DEVICE":"CUDA1"},"values":{"u-window":"16384"},"cacheModels":true}],"asked":["Not written: no alias on E1 holds the role «Main GPU». Start m on GPU 1?"],"acted":[["c22001","start"]],"told":"","on":false},'
     '"since":{"saved":[{"cellId":"c22001","config":{"MODEL_FILE":"m.gguf","CTX_SIZE":"8192","DEVICE":"CUDA1"},"values":{"u-window":"32768"},"cacheModels":true}],"asked":["Not written: no alias on E1 holds the role «Main GPU». Start m on GPU 1?"],"acted":[["c22001","start"]],"told":"","on":false,"order":["confirm","refreshTopology","act"]},'
     '"fields":{"saved":[],"asked":[],"acted":[],"told":"m starts by its fields: the caravan has not put it onto alias values, and its engine starts from alias commands. Put it onto alias values in its settings (“Put the assembly onto these values”), then start it here. Nothing was stopped or started.","on":true},'
     '"unread":{"saved":[],"asked":[],"acted":[],"told":"The aliases could not be read: the plan cannot write the values of m. Nothing was stopped or started.","on":true}}',
     "#651 шаг 5 (письмо координатора 13.12): вход доски сохраняет сборку на значениях с её значениями — окно 16384 остаётся при поле 8192, "
     "поле места идёт в конфиг; роль без алиаса названа перед вопросом; negative: сборка движка, который стартует из команд, без значений и "
     "непрочитанные алиасы — отказ словами: ничего не спрошено, не остановлено, не сохранено и не запущено, план на месте; #750: сборку "
     "сохранил другой, пока оператора спрашивали, — доска прочитана после ответа, и сохранено его окно 32768 с местом плана"),
    # 2026-11-08: the launch built under the map is no cell: its Start has the form fill a new assembly of the machine, the save with no cellId makes
    # it and names it, and the start asks for it by that name; the builder lets it go and the page chooses it at once, whatever the start says.
    # Issue #122: before the question the controller is asked which kept cell is that config's assembly (POST …/same-assembly), and its
    # answer decides — none: a new one; a kept one that stands: that one, named by its number and why; one that works: said, nothing starts;
    # no answer: said, nothing starts. The page compares nothing itself.
    ("board_plan_start_makes_the_launch", '',
     'await (async () => { const pl = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href); const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href);'
     ' const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);'
     ' const node = { id: "box", cpu: { ram: { totalGb: 60, usedGb: 10 } }, gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 0 }], servers: [] };'
     ' const plan = pl.MACHINE_PLAN; const b = mb.MACHINE_BUILD; const out = {};'
     ' const KEPT = "c8b5409a1"; const none = { ok: true, hostId: "box", cellId: null };'
     ' const press = async ({ answer = true, evict = "", refusal = false, blocked = false, same = none, kept = "", cards = null, stale = false, exact = false, fromSet = false, values = null } = {}) => { await bootBoard(); plan.clear(); b.reset(); node.servers.length = 0;'
     '   if (cards) st.ui.latestOnDemand = { answer: { groups: [{ id: "g", hostId: "box", on: true, cards, cells: [{ cellId: KEPT }] }] } };'
     '   if (kept) node.servers.push({ cellId: KEPT, phase: kept, slotConfig: { MODEL_FILE: "Zeta/Q4/z.gguf", RUNNER: "llama-server", MODEL_NAME: "zeta" }, cacheModels: false });'
     # `exact`: the set of a saved assembly, which left the prompt cache to the engine; the hidden form makes "0" of it and adds a default.
     # `fromSet`: a saved set standing in the settings step — the launch carries its mark to the save (issue #205).
     '   const set = exact ? { kind: "params", key: "cell:c22007", source: "cell", runner: "llama-server", fields: { CTX_SIZE: "5000", CACHE_PROMPT: "" }, values: {}, ok: true }'
     '     : fromSet ? { kind: "params", key: "set:cool", source: "owner", id: "cool", name: "Cool set", values: {}, ok: true } : null;'
     '   const form = exact ? { CTX_SIZE: "5000", CACHE_PROMPT: "0", BATCH_SIZE: "1024" } : {};'
     '   onE1(); Object.assign(b, { warnings: blocked ? { Zeta: { "llama-server": true } } : {}, host: "box", model: "Zeta", picked: { engine: "E1", quant: "Zeta/Q4/z.gguf", params: set ? set.key : "" }, held: { engine: { key: "E1", runner: "llama-server", name: "llama.cpp" }, quant: { name: "Q4", sizeGb: 1 }, params: set }, sets: fromSet ? [{ id: "cool", name: "Cool set", source: "owner", values: {} }] : [] });'
     '   b.drawn.runners = { rows: [{id: "llama-server", modelField: "MODEL_FILE"}], gate: () => ({ok:true}) }; b.fix();'
     '   mh.MACHINE_PICK.cellId = "new"; mh.MACHINE_PICK.cells = new Map([["new", { name: "Zeta · Q4", host: "box", fit: { how: "card", bytes: 2 ** 30, fields: { ENV: "" }, oneCard: true } }],'
     '     [KEPT, { name: "Zeta · Q4", modelWord: "Zeta/Q4/z.gguf", fullName: "acme/Zeta · Q4", host: "box", fit: { how: "card", bytes: 2 ** 30, fields: { ENV: "" }, oneCard: true } }]]);'
     '   plan.set("new", { how: "card", fields: { ENV: "CUDA_VISIBLE_DEVICES=0" } });'
     '   if(evict){ Object.assign(node.servers[0],{pid:21,gpuMem:{0:1024}}); plan.evict=[KEPT]; plan.destination="0"; }'
     '   const aliases=values?onValues():null; if(values)plan.fields.MAIN_GPU="0";'
     '   const filled = []; setv("launch-config.LaunchConfig", { caravan: () => ({ state: "values", id: "E1", values: {} }), of: (o) => { filled.push({ host: o.host, runner: o.runner, file: o.file, fields: o.fields, exact: o.exact });'
     '     const config = { MODEL_FILE: o.file, RUNNER: o.runner, MODEL_NAME: "zeta", ...form };'
     '     const build=values?bv.PlannedBuild.made({config,values,engineId:o.engineId,aliases,row:{roleFields:{"primary-gpu":["MAIN_GPU"]}}}):bv.PlannedBuild.onFields(config,o.engineId);'
     '     return {config,cacheModels:true,values,build}; } });'
     '   globalThis.__stubReturns["topology-render.machinePageNode"] = () => node;'
     '   globalThis.__stubReturns["dialogs.appConfirm"] = async (q) => { globalThis.__calls.push(["confirm", q]); if (stale) node.servers[0].phase = "starting";'
     '     if(evict==="stopping")globalThis.__stubReturns["topology-nodes.machinePageView"]=n=>({...n,servers:n.servers.map(s=>({...s,phase:"stopping"}))});'
     '     if(evict==="replaced")node.servers[0].pid++;'
     '     if(evict==="short")Object.assign(globalThis.__fetchReply["/api/cell-ram-plan"].train.memory.cards[0],{freeMiB:512,shortGiB:.5});'
     '     return evict!=="cancel"; };'
     '   globalThis.__stubReturns["remote-cells.cellConfigChecked"] = (config) => ({ config, refused: "" });'
     # A start that went through is seen on the topology, under the cell's name, with the port its run leased.
     '   globalThis.__stubReturns["remote-cells.cellServiceAction"] = async (id, a) => { globalThis.__calls.push(["act", id, a]);'
     '     const row = node.servers.find((s) => s.cellId === id); if(a==="stop"){row.phase="stopped";globalThis.__stubReturns["topology-nodes.machinePageView"]=n=>n;} if (answer && a === "start") { if (row) Object.assign(row, { port: 22101, phase: "starting" }); else node.servers.push({ cellId: id, port: 22101, phase: "starting" }); } return answer; };'
     '   globalThis.__fetchReply["/api/topology/server-cell/save-config"] = { ok: true, hostId: "box", cellId: "c3f9a02b1" };'
     '   globalThis.__fetchReply["/api/topology/server-cell/same-assembly"] = same;'
     '   if(!blocked){await mountDraft(b,node,refusal); filled.length=0;}'
     '   docFire("click", { target: { closest: (sel) => (sel === "[data-machine-plan-start]" ? {} : null) }, preventDefault() {} }); await settle(); await settle();'
     '   const r = { filled, same: globalThis.__fetchCalls.filter((c) => c.path.endsWith("/same-assembly")).map((c) => JSON.parse(c.body)),'
     '               saved: globalThis.__fetchCalls.filter((c) => c.path.endsWith("/save-config")).map((c) => JSON.parse(c.body)),'
     '               asked: globalThis.__calls.filter((c) => c[0] === "confirm").map((c) => c[1]), acted: globalThis.__calls.filter((c) => c[0] === "act").map((c) => c.slice(1)),'
     '               told: E("toast").textContent, launch: !!b.launch(), chosen: mh.MACHINE_PICK.cellId, plan: [plan.on, plan.cellId] };'
     '   reset(); return r; };'
     ' const denied=await press({refusal:true});'
     ' if(denied.same.length||denied.asked.length||denied.saved.length||denied.acted.length)throw Error("unsupported fallback on a registry engine");'
     ' for(const evict of ["cancel","replaced","short","stopping","confirmed"]){'
     '   const r=await press({evict,kept:"running"});'
     '   if(r.asked.length!==1 || !r.asked[0].includes("acme/Zeta"))throw Error("missing occupant "+JSON.stringify(r));'
     '   if(evict==="confirmed"){'
     '     if(r.saved.length!==1 || JSON.stringify(r.acted)!==JSON.stringify([[KEPT,"stop"],["c3f9a02b1","start"]]))throw Error("confirmed stops");'
     '   }else if(r.saved.length||r.acted.length)throw Error("unsafe eviction "+evict);'
     ' }'
     ' out.started = await press(); out.refused = await press({ answer: false }); out.blocked = await press({ blocked: true });'
     ' out.reused = await press({ same: { ok: true, hostId: "box", cellId: KEPT }, kept: "stopped" });'
     ' for (const cards of [[0], [0,1]]) {'
     '   const args = { cards, same: { ok: true, hostId: "box", cellId: KEPT }, kept: "stopped" };'
     '   const allowed = await press(args);'
     '   if (JSON.stringify(allowed) !== JSON.stringify(out.reused)) throw Error("enabled group must reuse the stopped assembly");'
     '   const changed = await press({ ...args, stale: true });'
     '   if (changed.asked.length !== 1 || changed.saved.length || changed.acted.length) throw Error("another start during confirmation");'
     '   const refused = await press({ ...args, answer: false });'
     '   if (refused.saved.length !== 1 || refused.saved[0].cellId !== KEPT || refused.acted.length !== 1 || refused.acted[0][0] !== KEPT'
     '     || !refused.plan[0] || refused.plan[1] !== KEPT) throw Error("the controller refused: retain that assembly without a second start");'
     ' }'
     ' out.runs = await press({ same: { ok: true, hostId: "box", cellId: KEPT }, kept: "running" });'
     ' out.unseen = await press({ same: { ok: true, hostId: "box", cellId: KEPT } });'
     ' out.unread = await press({ same: { __status: 500, error: "the controller fell" } });'
     ' out.wordless = await press({ same: { ok: true } });'
     ' out.exact = await press({ exact: true });'
     ' out.fromSet = await press({ fromSet: true });'
     ' out.reusedFromSet = await press({ fromSet: true, same: { ok: true, hostId: "box", cellId: KEPT }, kept: "stopped" });'
     ' out.onValues = await press({ values: { context: "8192" } });'
     ' plan.clear(); b.reset(); mh.MACHINE_PICK.cellId = ""; return out; })()',
     json.dumps({
         "started": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}] * 2,
                     "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}] * 2,
                     "saved": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1", "cacheModels": True}],
                     "asked": ["Make assembly Zeta · Q4 and start it on GPU 0?"], "acted": [["c3f9a02b1", "start"]], "told": "",
                     "launch": False, "chosen": "c3f9a02b1", "plan": [False, ""]},
         "refused": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}] * 2,
                     "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}] * 2,
                     "saved": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1", "cacheModels": True}],
                     "asked": ["Make assembly Zeta · Q4 and start it on GPU 0?"], "acted": [["c3f9a02b1", "start"]], "told": "",
                     "launch": False, "chosen": "c3f9a02b1", "plan": [True, "c3f9a02b1"]},
         "blocked": {"filled": [], "same": [], "saved": [], "asked": [], "acted": [], "told": "", "launch": False, "chosen": "new", "plan": [True, "new"]},
         "reused": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}] * 2,
                    "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}] * 2,
                    "saved": [{"cellId": "c8b5409a1", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1", "cacheModels": False}],
                    "asked": ["This machine already has this assembly: assembly c8b5409a1 (acme/Zeta · Q4) — the same engine ID, model file and settings, "
                              "and a machine keeps no second copy of an assembly. Start c8b5409a1 on GPU 0?"],
                    "acted": [["c8b5409a1", "start"]], "told": "", "launch": False, "chosen": "c8b5409a1", "plan": [False, ""]},
         "runs": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}],
                  "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}], "saved": [], "asked": [], "acted": [],
                  "told": "This assembly already runs on this machine: assembly c8b5409a1 (acme/Zeta · Q4) — the same engine ID, model file and settings. No second copy is made.",
                  "launch": True, "chosen": "new", "plan": [True, "new"]},
         "unseen": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}],
                    "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}], "saved": [], "asked": [], "acted": [],
                    "told": "The controller says this machine has this assembly already, as assembly c8b5409a1, which this page does not show yet. Nothing was started: try again.",
                    "launch": True, "chosen": "new", "plan": [True, "new"]},
         "unread": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}],
                    "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}], "saved": [], "asked": [], "acted": [],
                    "told": "Could not ask the controller whether this machine has this assembly already: the controller fell. Nothing was started.",
                    "launch": True, "chosen": "new", "plan": [True, "new"]},
         "wordless": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}],
                      "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}], "saved": [], "asked": [], "acted": [],
                      "told": "Could not ask the controller whether this machine has this assembly already: the answer named no assembly. Nothing was started.",
                      "launch": True, "chosen": "new", "plan": [True, "new"]},
         "exact": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {"CTX_SIZE": "5000", "CACHE_PROMPT": ""}, "exact": True}] * 2,
                   "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "CTX_SIZE": "5000", "CACHE_PROMPT": "", "BATCH_SIZE": "", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}] * 2,
                   "saved": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "CTX_SIZE": "5000", "CACHE_PROMPT": "", "BATCH_SIZE": "",
                                                           "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1", "cacheModels": True}],
                   "asked": ["Make assembly Zeta · Q4 and start it on GPU 0?"], "acted": [["c3f9a02b1", "start"]], "told": "",
                   "launch": False, "chosen": "c3f9a02b1", "plan": [False, ""]},
         # issue #205: a launch taken from a saved set carries its mark to the save — beside the config, never in it; a reuse too.
         "fromSet": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}] * 2,
                     "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}] * 2,
                     "saved": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1",
                                "cacheModels": True, "setProvenance": {"id": "cool", "name": "Cool set"}}],
                     "asked": ["Make assembly Zeta · Q4 and start it on GPU 0?"], "acted": [["c3f9a02b1", "start"]], "told": "",
                     "launch": False, "chosen": "c3f9a02b1", "plan": [False, ""]},
         "reusedFromSet": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}] * 2,
                           "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1"}] * 2,
                           "saved": [{"cellId": "c8b5409a1", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1",
                                      "cacheModels": False, "setProvenance": {"id": "cool", "name": "Cool set"}}],
                           "asked": ["This machine already has this assembly: assembly c8b5409a1 (acme/Zeta · Q4) — the same engine ID, model file and settings, "
                                     "and a machine keeps no second copy of an assembly. Start c8b5409a1 on GPU 0?"],
                           "acted": [["c8b5409a1", "start"]], "told": "", "launch": False, "chosen": "c8b5409a1", "plan": [False, ""]},
         "onValues": {"filled": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf", "fields": {}, "exact": False}] * 2,
                      "same": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1", "values": {"context": "8192", "laid": "0"}}] * 2,
                      "saved": [{"hostId": "box", "config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server", "MODEL_NAME": "zeta", "ENV": "CUDA_VISIBLE_DEVICES=0", "trainLayout": {}}, "engineId": "E1",
                                 "values": {"context": "8192", "laid": "0"}, "cacheModels": True}],
                      "asked": ["Make assembly Zeta · Q4 and start it on GPU 0?"], "acted": [["c3f9a02b1", "start"]], "told": "",
                      "launch": False, "chosen": "c3f9a02b1", "plan": [False, ""]},
     }, ensure_ascii=False, separators=(",", ":")),
     "запуск сборки: конфиг ячейки собран из данных запуска (без порта), контроллер спрошен, какая сохранённая сборка — та же (issue #122), "
     "сохранение без имени ячейки её создаёт, старт — по имени, которое дал контроллер; вопрос называет запуск его моделью; сборка отпускает места, "
     "страница выбирает новую ячейку; negative: старт отказан — ячейка уже есть, и план остаётся на ней, а не на сборке: второй Start не создаст вторую ячейку; "
     "issue #122: контроллер назвал хранимую — вопрос называет её номером и почему, сохраняется и стартует она, новой нет; negative: хранимая работает — "
     "сказано номером, ничего не стартует; контроллер назвал сборку, которой страница не видит, ответа нет или в нём нет номера — сказано, ничего не стартует, "
     "новая не делается по догадке; issue #122: набор из сборки — контроллер спрошен и сохраняется её конфиг: переключатель, оставленный движку, пуст, "
     "а не «0» скрытой формы, умолчания формы не вписаны; issue #205: запуск из сохранённого набора несёт его метку сохранению — рядом с конфигом, "
     "не полем его, и хранимую сборку тоже: метка последнего набора перезаписывает прежнюю; #651 шаг 5.4c: запуск на ID, что стартует из "
     "значений, — контроллер спрошен о копии с его значениями, и сохранение несёт их с местом плана, положенным сборкой, над конфигом; Ревью, Important 1: контроллер спрошен о той сборке, что шлёт сохранение, — место плана уже положено (ENV, значения раскладки), "
     "который держит старт"),
    # #651 step 5.4c: the builder's line of a launch on values is asked of its values — the line its start sends —; a launch on fields of
    # its config alone, as before.
    ("builder_line_is_asked_of_the_values", '',
     'await (async () => { const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href); await bootBoard();'
     ' const deps = mb.MACHINE_BUILD.panel.deps; globalThis.__fetchReply["/api/llama-command-preview"] = { ok: true, tokens: [] };'
     ' await deps.preview({ RUNNER: "llama-server" }, { context: "8192" }); await deps.preview({ RUNNER: "vllm" }, null);'
     ' await deps.preview({ RUNNER: "llama-server" }, { context: "4096" }, "E4");'
     ' const r = globalThis.__fetchCalls.filter((c) => c.path.endsWith("/llama-command-preview")).map((c) => JSON.parse(c.body)); reset(); return r; })()',
     json.dumps([{"config": {"RUNNER": "llama-server"}, "runnerCommand": True, "values": {"context": "8192"}},
                 {"config": {"RUNNER": "vllm"}, "runnerCommand": True},
                 {"config": {"RUNNER": "llama-server"}, "runnerCommand": True, "values": {"context": "4096"}, "engineId": "E4"}],
                ensure_ascii=False, separators=(",", ":")),
     "#651 шаг 5.4c: строку запуска на значениях сборщик спрашивает с его значениями — ту, что пошлёт старт; negative: запуск на полях — "
     "по конфигу, без значений; находка ревью 3: строка сохранённой сборки (перенос части) — и с ID движка её записи"),
    # #651 step 5.4d: the card «По умолчанию» asks what the caravan sets at a new start of the start's own computation
    # (LaunchConfig.caravan), and orders it by the page's one AliasFavorites — the stars the Settings tab sets.
    ("builder_default_card_is_the_starts_own", '',
     'await (async () => { const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);'
     ' const lc = await import(pathToFileURL(process.env.JS_ROOT + "/launch-catalog.js").href); await bootBoard(); const b = mb.MACHINE_BUILD;'
     ' const asked = []; setv("launch-config.LaunchConfig", { caravan: (launch) => { asked.push(launch); return { state: "values", id: "E1", values: { context: "4096" } }; } });'
     ' const said = b.caravan({ host: "box", runner: "llama-server", file: "Zeta/Q4/z.gguf" });'
     ' bv.AliasCatalogReader.PAGE.data = null; bv.AliasCatalogReader.PAGE.asking = null; globalThis.__fetchCalls.length = 0; await b.aliases(false);'
     ' const aliases = { read: bv.AliasCatalogReader.PAGE.data !== null, asked: calls().filter((p) => p === "/api/aliases").length };'
     ' const r = { said, asked, stars: b.favorites() === lc.LAUNCH_CATALOG.favorites, aliases }; reset(); return r; })()',
     json.dumps({"said": {"state": "values", "id": "E1", "values": {"context": "4096"}},
                 "asked": [{"host": "box", "runner": "llama-server", "file": "Zeta/Q4/z.gguf"}], "stars": True,
                 "aliases": {"read": True, "asked": 1}},
                ensure_ascii=False, separators=(",", ":")),
     "#651 шаг 5.4d: карточка «По умолчанию» спрашивает расчёт старта, берёт звёзды страницы — одни на вкладку «Настройки» и сборщик — "
     "и читает алиасы страницы (GET /api/aliases), которыми называет значения"),
    # Issue #124: the topology says "stopped" ~4 s before the card lets go of a cell's memory; the board reads the machine as its page does
    # (topology-nodes.js machinePageView): a copy of the launch's assembly that is still stopping is one that runs, and nothing starts on it yet.
    ("board_plan_start_reads_the_page_phase", '',
     'await (async () => { const pl = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href); const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href);'
     ' const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);'
     ' const node = { id: "box", cpu: { ram: { totalGb: 60, usedGb: 10 } }, gpus: [{ index: 0, memoryTotalMiB: 24576, memoryUsedMiB: 0 }],'
     '   servers: [{ cellId: "c3f9a02b1", phase: "stopped", slotConfig: { MODEL_FILE: "Zeta/Q4/z.gguf", RUNNER: "llama-server" }, cacheModels: true }] };'
     ' const plan = pl.MACHINE_PLAN; const b = mb.MACHINE_BUILD; const out = {};'
     ' const press = async (view, answer) => { await bootBoard(); plan.clear(); b.reset(); if (answer) globalThis.__fetchReply["/api/topology/server-cell/save-config"] = answer;'
     '   onE1(); Object.assign(b, { warnings: {}, host: "box", model: "Zeta", picked: { engine: "E1", quant: "Zeta/Q4/z.gguf", params: "" }, held: { engine: { key: "E1", runner: "llama-server", name: "llama.cpp" }, quant: { name: "Q4", sizeGb: 1 }, params: null } });'
     '   b.drawn.runners = { rows: [{id: "llama-server", modelField: "MODEL_FILE"}], gate: () => ({ok:true}) }; b.fix();'
     '   mh.MACHINE_PICK.cellId = "new"; mh.MACHINE_PICK.cells = new Map([["new", { name: "Zeta · Q4", host: "box", fit: { how: "card", bytes: 2 ** 30, fields: { ENV: "" }, oneCard: true } }],'
     '     ["c3f9a02b1", { name: "Zeta · Q4", modelWord: "Zeta/Q4/z.gguf", host: "box", fit: { how: "card", bytes: 2 ** 30, fields: { ENV: "" }, oneCard: true } }]]);'
     '   plan.set("new", { how: "card", fields: { ENV: "CUDA_VISIBLE_DEVICES=0" } });'
     '   setv("launch-config.LaunchConfig", { caravan: () => ({ state: "values", id: "E1", values: {} }), of: (o) => ({ config: { MODEL_FILE: o.file, RUNNER: o.runner }, cacheModels: true, build:bv.PlannedBuild.onFields({},o.engineId) }) });'
     '   globalThis.__stubReturns["topology-render.machinePageNode"] = () => node; globalThis.__stubReturns["topology-nodes.machinePageView"] = view;'
     '   globalThis.__fetchReply["/api/topology/server-cell/same-assembly"] = { ok: true, hostId: "box", cellId: "c3f9a02b1" };'
     '   globalThis.__stubReturns["dialogs.appConfirm"] = async () => true;'
     '   globalThis.__stubReturns["remote-cells.cellConfigChecked"] = (config) => ({ config, refused: "" });'
     '   globalThis.__stubReturns["remote-cells.cellServiceAction"] = async (id, a) => { globalThis.__calls.push(["act", id, a]); return true; };'
     '   await mountDraft(b,node);'
     '   docFire("click", { target: { closest: (sel) => (sel === "[data-machine-plan-start]" ? {} : null) }, preventDefault() {} }); await settle(); await settle();'
     '   const r = { toast: E("toast").textContent, warned: E("toast").innerHTML.split("</svg> ")[1] || "", acted: globalThis.__calls.filter((c) => c[0] === "act").map((c) => c.slice(1)),'
     '               saved: globalThis.__fetchCalls.filter((c) => c.path.endsWith("/save-config")).map((c) => JSON.parse(c.body).cellId ?? null) };'
     '   reset(); return r; };'
     ' out.stopping = await press((n) => ({ ...n, servers: n.servers.map((s) => ({ ...s, phase: "stopping" })) }));'
     ' out.stopped = await press((n) => n); out.unsure = await press((n) => n, { ok: true, cellId: "c3f9a02b1", autostart: { ok: false, error: "no answer" } });'
     ' plan.clear(); b.reset(); mh.MACHINE_PICK.cellId = ""; return out; })()',
     '{"stopping":{"toast":"This assembly already runs on this machine: assembly c3f9a02b1 (Zeta · Q4) — the same engine ID, model file and settings. No second copy is made.","warned":"","acted":[],"saved":[]},'
     '"stopped":{"toast":"","warned":"","acted":[["c3f9a02b1","start"]],"saved":["c3f9a02b1"]},'
     '"unsure":{"toast":"","warned":"Saved. The machine did not confirm the new autostart settings. no answer","acted":[["c3f9a02b1","start"]],"saved":["c3f9a02b1"]}}',
     "issue #124: копия той же сборки, которая ещё останавливается (так её читает страница), — работающая: «уже работает», ничего не "
     "сохранено и не запущено поверх её неосвобождённой памяти; negative: остановленная до конца — запускается она же, второй не делают (issue #110). "
     "#772: машина не подтвердила автозапуск сохранённой сборки — пуск по плану говорит об этом"),
    # Issue #124: a plan that lays a cell where another stands stops that one and waits for it — by the page's phase, until its memory is free,
    # not by the topology's first "stopped": the start would have gone onto a card that still held the other's 31 GB.
    ("board_plan_waits_until_the_page_says_freed", '',
     'await (async () => { const pl = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href); const mh = await import(pathToFileURL(process.env.JS_ROOT + "/machine-head.js").href);'
     ' const node = { id: "box", cpu: { ram: { totalGb: 60, usedGb: 10 } }, gpus: [],'
     '   servers: [{ cellId: "c22001", phase: "stopped", slotConfig: { MODEL_FILE: "m.gguf" }, cacheModels: true }, { cellId: "c22002", phase: "stopped", slotConfig: { MODEL_FILE: "o.gguf" } }] };'
     ' const plan = pl.MACHINE_PLAN; await bootBoard(); plan.clear();'
     ' mh.MACHINE_PICK.cells = new Map([["c22001", { name: "m", modelWord: node.servers[0].slotConfig.MODEL_FILE, host: "box", fit: { how: "free", fields: {} } }], ["c22002", { name: "o", host: "box", fit: { how: "free", fields: {} } }]]);'
     ' plan.set("c22001", { how: "free", fields: { DEVICE: "CUDA1" } }, { evict: ["c22002"] }); let stopping = true;'
     # Before the neighbour is stopped the controller says once more that the start would go (#753); the question is the one the page drew.
     ' const { MACHINE_BUILD } = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href); globalThis.__fetchReply["/api/cell-ram-plan"] = { ok: true, start: { starts: true } };'
     ' Object.assign(MACHINE_BUILD.train.place, { hostId: "box", target: { cellId: "c22001", evict: [{ cellId: "c22002", pid: 7 }], fields: {}, build: { laid: () => ({ config: {}, values: {} }) } } });'
     ' globalThis.__stubReturns["topology-render.machinePageNode"] = () => node;'
     ' globalThis.__stubReturns["topology-nodes.machinePageView"] = (n) => (stopping ? { ...n, servers: n.servers.map((s) => (s.cellId === "c22002" ? { ...s, phase: "stopping" } : s)) } : n);'
     ' globalThis.__stubReturns["dialogs.appConfirm"] = async () => true;'
     ' globalThis.__stubReturns["remote-cells.cellServiceAction"] = async (id, a) => { globalThis.__calls.push(["act", id, a]); if (a === "start") node.servers[0].phase = "starting"; return true; };'
     ' docFire("click", { target: { closest: (sel) => (sel === "[data-machine-plan-start]" ? {} : null) }, preventDefault() {} }); await settle(); await settle();'
     ' const acts = () => globalThis.__calls.filter((c) => c[0] === "act").map((c) => c.slice(1));'
     ' const saves = () => globalThis.__fetchCalls.filter((c) => c.path.endsWith("/save-config")).length;'
     ' const during = { acted: acts(), saved: saves(), busy: plan.busy };'
     ' stopping = false; tick(1500); await settle(); await settle();'
     ' const after = { acted: acts(), saved: saves(), busy: plan.busy }; reset(); plan.clear(); return { during, after }; })()',
     '{"during":{"acted":[["c22002","stop"]],"saved":0,"busy":true},"after":{"acted":[["c22002","stop"],["c22001","start"]],"saved":1,"busy":false}}',
     "issue #124: план, которому уступают место, ждёт уступившую, пока страница говорит «останавливается» (карта ещё держит её память): "
     "ни сохранения, ни старта; память свободна — сохранено и запущено; negative: не по первому «stopped» топологии"),
    ("board_drag_selects_shared_cell_workspace", '',
     'await (async () => { const pl = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href);'
     ' const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);'
     ' pl.MACHINE_DRAG.bound = false; await bootBoard(); const b = mb.MACHINE_BUILD;'
     ' b.picked.params = "draft"; pl.MACHINE_DRAG.choose("c22001"); const inspected = b.inspected;'
     ' pl.MACHINE_DRAG.choose(mb.MachineBuild.KEY); const result = [inspected, b.inspected, b.picked.params]; b.reset(); return result; })()',
     '["c22001","","draft"]',
     "перенос существующей ячейки открывает её действия в общей области без предварительного клика; перенос новой сборки возвращает область сборке, черновик не меняется"),
    # The workspace exposes this cell's confirmed Stop; the drag uses that same action.
    ("board_drag_down_presses_the_rows_own_stop", '',
     'await (async () => { const pl = await import(pathToFileURL(process.env.JS_ROOT + "/machine-plan.js").href); pl.MACHINE_DRAG.bound = false; await bootBoard();'
     ' globalThis.CSS ??= {}; globalThis.CSS.escape ??= String; const asked = []; const was = document.querySelector;'
     ' document.querySelector = (sel) => { asked.push(sel); return { click() { asked.push("clicked"); } }; };'
     ' try { pl.MACHINE_DRAG.stop("c22001"); } finally { document.querySelector = was; } return asked; })()',
     '["[data-t=\\"launch-safety-toggle\\"][data-t-id=\\"c22001:power\\"][data-node-cell-stop], [data-t=\\"machine-model-stop\\"][data-t-id=\\"c22001\\"]","clicked"]',
     "вход доски: перетащенная вниз работающая ячейка жмёт своё «Остановить» с подтверждением: тумблер питания, где страница рисует сборку (у окна ячейки своей кнопки нет с issue #87), и «Остановить» строки, где сборки нет; negative: не имя, которого больше нигде нет (тогда ничего бы не остановилось, молча)"),
    ("board_boot_order", '', 'await (async () => { await bootBoard(); const n = names(); const pos = (x) => n.indexOf(x); return [n.slice(0, 6), document.documentElement.lang === "en", pos("bindMonitorDrawer") >= 0, pos("loadState") < pos("setActiveView"), n.filter((x) => x === "renderAll").length, calls(), timers.map((t) => t.every).filter(Boolean), n.slice(-3), n.filter((x) => x === "mountScoutAdd").length]; })()',
     '[["initDialogLlamas","initOnboarding","CHECKOUT_CHIP.bind","mountScoutAdd","bindMonitorDrawer","loadState"],true,true,true,0,["/api/auth/me"],[60000,60000],["fetchProxyDailyStats","refreshRouteErrBadges","applyTopologyUpdate"],1]',
     "доска (i18n настоящий, initLanguage не записывается): онбординг после ламы, чтение чипа ветки при возврате и поле «＋ Добавить скаута» связаны один раз и до загрузки состояния, монитор-ящик привязан, loadState → setActiveView, renderAll не зовётся сам (только хук языка), чип пользователя спрошен и с его ответом доска рисуется ещё раз (#787), два интервала по 60 с"),
    ("board_ready_hides_loader_when_filled", '', 'await (async () => { await bootBoard(); tick(500); const early = globalThis.__hidden; E("topologyClients").children = [1]; globalThis.__q["[data-node-cell-port]"] = {}; tick(200); const filled = globalThis.__hidden; document.body.dataset.tState = "ready"; tick(200); await settle(); return [early, filled, globalThis.__hidden, timers.some((t) => !t.every && t.at > now)]; })()', '[0,0,1,false]',
     "лоадер прячется, когда доска сказала «готово» (её первая отрисовка, refreshTopology); опрос прекращается. negative: "
     "лейна клиентов и порт ячейки — ещё не готовность: раньше лоадер ждал ячейку, а на главной доске ячеек нет с окон машин, "
     "и доска без машин стояла под заставкой все 15 с (2026-10-11)"),
    ("board_ready_on_error_too", '', 'await (async () => { await bootBoard(); tick(500); const early = globalThis.__hidden; document.body.dataset.tState = "error"; tick(200); await settle(); return [early, globalThis.__hidden]; })()', '[0,1]',
     "доска сказала, почему не готова, — лоадер прячется: причина на странице, а не под заставкой"),
    ("board_marks_its_view", '', 'await (async () => { const bv = (await import(pathToFileURL(process.env.JS_ROOT + "/board-view.js").href)).BOARD_VIEW; document.documentElement.dataset = {};'
     ' await bootBoard(); const main = document.documentElement.dataset.boardView; reset(); bv.machine = "box"; document.documentElement.dataset = {};'
     ' try { await bootBoard(); return [main, document.documentElement.dataset.boardView]; } finally { bv.machine = null; } })()', '["main","machine"]',
     "до первой отрисовки страница говорит, какая она доска (data-board-view на <html>): главная или окно машины — по ней стили прячут лишнее"),
    ("board_machine_open_link", '', 'await (async () => { await bootBoard(); const opened = []; globalThis.open = (...a) => { opened.push(a.slice(0, 2)); return { focus() {} }; };'
     ' const LINK = "[data-machine-open]", CARD = ".machine-glance[data-node-id]", OWN = "[data-open-chart],[data-open-route-activity],a,button,input,select,textarea";'
     ' let followed = 0; const link = { dataset: { machineOpen: "h2" } }; const card = { dataset: { nodeId: "h3" }, querySelector: (sel) => (sel === LINK ? { click() { followed += 1; } } : null) };'
     ' const ev = (hits, extra = {}) => ({ target: { closest: (sel) => hits[sel] ?? null }, button: 0, prevented: 0, preventDefault() { this.prevented += 1; }, ...extra });'
     ' const onLink = ev({ [LINK]: link, [CARD]: card, [OWN]: link }); fire("topologyLlamaServers", "click", onLink); const afterLink = followed;'
     ' const meta = ev({ [CARD]: card }, { metaKey: true }); fire("topologyLlamaServers", "click", meta);'
     ' const chart = ev({ [CARD]: card, [OWN]: {} }); fire("topologyLlamaServers", "click", chart);'
     ' const shifted = ev({ [CARD]: card }, { shiftKey: true }); fire("topologyLlamaServers", "click", shifted);'
     ' const rightButton = ev({ [CARD]: card }, { button: 2 }); fire("topologyLlamaServers", "click", rightButton);'
     ' const off = ev({}); fire("topologyLlamaServers", "click", off); const before = followed;'
     ' const body = ev({ [CARD]: card }); fire("topologyLlamaServers", "click", body);'
     ' delete globalThis.open; return [opened, afterLink, before, followed, [onLink, meta, body].map((x) => x.prevented), (E("topologyLlamaServers").listeners.click || []).length]; })()',
     '[[],0,0,1,[0,0,0],1]',
     "машину открывает её имя и вся карточка в ЭТОЙ ЖЕ вкладке (2026-10-17: был отдельным окном; 2026-10-12: кнопки ↗ Open больше нет): "
     "щелчок по телу карточки идёт по ссылке имени, окон скрипт не открывает (window.open не вызван), preventDefault не нужен, слушатель один, "
     "на статичной лейне; negative: щелчок по самой ссылке — дело браузера (скрипт не вмешивается, ссылку не нажимает второй раз), "
     "с модификатором, правой кнопкой, по графику и кнопке на карточке и мимо карточек — ничего"),
    ("board_ready_gives_up_after_15s", '', 'await (async () => { await bootBoard(); tick(15200); await settle(); return globalThis.__hidden; })()', '1', "boundary: доска так и не заполнилась — лоадер всё равно прячется через 15 с"),
    ("board_loadstate_failure", 'globalThis.__stubReturns["polling.loadState"] = async () => { throw new Error("state down"); };', 'await (async () => { await bootBoard(); return [globalThis.__hidden, document.body.dataset.tState, document.body.dataset.tStateDetail, E("toast").textContent, names().includes("setActiveView"), names().includes("fetchProxyDailyStats")]; })()',
     '[1,"error","state down","state down",false,true]', "negative: отказ loadState — лоадер спрятан, состояние error с причиной, тост; вид не переключается, а фоновые загрузки всё равно идут"),
    ("board_user_chip_only_when_signed_in", '', 'await (async () => { await bootBoard(); const off = E("userChip").hidden; reset(); globalThis.__fetchReply["/api/auth/me"] = { enabled: true, authenticated: true, user: "admin", role: "viewer" }; await bootBoard(); return [off, E("userChip").hidden, E("userChipName").textContent, docListeners.click.filter((l) => l.capture).length]; })()',
     '[true,false,"admin · viewer",4]', "Чип скрыт без входа и показывает имя с ролью после входа. Четыре меню закрываются в capture-фазе до остановки клика "
     "другой кнопкой в шапке. Это меню аккаунта, языка, машин и карт железа."),
    ("the_board_is_drawn_again_when_it_is_known_who_looks", '',
     r"""await (async () => { const seen = [], role = () => String(st.ui.accountRole), drawn = () => ["applyTopologyUpdate", "renderTopology"].map((one) => names().filter((x) => x === one).length);
       const start = async (reply) => { reset(); st.ui.accountRole = null; let open; const gate = new Promise((go) => { open = go; }); const real = globalThis.fetch, asked = [];
         globalThis.fetch = async (path, ...rest) => { if (path !== "/api/auth/me") return real(path, ...rest); asked.push(path); if (asked.length === 1) { await gate; if (reply instanceof Error) throw reply; } return real(path, ...rest); };
         try { globalThis.__fetchReply["/api/auth/me"] = reply instanceof Error ? { enabled: true, authenticated: true, user: "guest", role: "viewer" } : reply; await bootBoard();
           const before = role(), had = drawn(), since = () => drawn().map((n, i) => n - had[i]); open(); await settle(); const heard = [role(), since(), asked.length]; tick(3000); await settle(); return [before, heard, [role(), since(), asked.length, E("userChip").hidden]]; }
         finally { globalThis.fetch = real; } };
       seen.push(await start({ enabled: true, authenticated: true, user: "guest", role: "viewer" }), await start({ enabled: false }), await start(new TypeError("Failed to fetch"))); return seen; })()""",
     '[["null",["viewer",[1,0],1],["viewer",[1,0],1,false]],["null",["admin",[1,0],1],["admin",[1,0],1,true]],["null",["null",[0,0],1],["viewer",[1,0],2,false]]]',
     "кто смотрит, Караван говорит позже первой отрисовки (#787): страница рисуется ещё раз, один, и кнопки администратора встают на место; рисует её тот, кто ждёт конца нажатия (#764); "
     "ответа нет — роль не известна, и через 3 с страница спрашивает снова, а не остаётся без кнопок до перезагрузки; negative: известную роль второй раз не спрашивают"),
    # Issue #753: a page drawn before /api/auth/me answered is drawn again with the answer: the power of its path is an administrator's to press.
    ("board_who_looks_comes_after_the_page", '', 'await (async () => { const { BOARD_VIEW } = await import(pathToFileURL(process.env.JS_ROOT + "/board-view.js").href); const run = async (me, machine = "box") => { reset(); st.ui.accountRole = null; const seen = [];'
     ' for (const name of ["patchMachinePage", "applyTopologyUpdate", "renderTopology"]) globalThis.__stubReturns["topology-render." + name] = () => { seen.push([name, st.ui.accountRole]); };'
     ' globalThis.__fetchReply["/api/auth/me"] = me; BOARD_VIEW.machine = machine; try { await bootBoard(); } finally { BOARD_VIEW.machine = null; } return seen; };'
     ' const signed = (role) => ({ enabled: true, authenticated: true, user: "u", role });'
     ' return [await run(signed("admin")), await run({ enabled: false }), await run(signed("viewer")), await run({ enabled: true, authenticated: false }), await run(signed("admin"), null), await run({ __status: 502 })]; })()',
     '[[["applyTopologyUpdate","admin"]],[["applyTopologyUpdate","admin"]],[["applyTopologyUpdate","viewer"]],[["applyTopologyUpdate",""]],[["applyTopologyUpdate","admin"]],[]]',
     "#753: ответ «кто вошёл» пришёл — страница машины рисуется по нему сразу, не дожидаясь следующего чтения: «Питание» администратора не говорит «только администратор»; главная доска — так же (#787); рисует та, "
     "что ждёт конца нажатия (#764): нажатое не подменяется под рукой; negative: контроллер на вопрос не ответил — рисовать заново нечего"),
    # Issue #753: one lost answer took an administrator for a viewer until the page was reloaded. It is asked for again, and nobody known is no viewer meanwhile.
    ("board_who_looks_is_asked_until_it_answers", '', 'await (async () => { const { MACHINE_BUILD } = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href);'
     ' const signed = (role) => ({ enabled: true, authenticated: true, user: "u", role }), cut = () => { throw new TypeError("network down"); }, busy = () => ({ __status: 503, error: "busy" });'
     ' const run = async (answers, waits, routing = false) => { reset(); st.ui.accountRole = null; if (routing) globalThis.ROUTER_STANDALONE = true; let asked = 0; const seen = [];'
     '   globalThis.__fetchReply["/api/auth/me"] = () => { const one = answers[Math.min(asked, answers.length - 1)]; asked += 1; return typeof one === "function" ? one() : one; };'
     '   const say = () => seen.push([asked, st.ui.accountRole, MACHINE_BUILD.panel.deps.admin(), !E("userChip").hidden]); await bootBoard(); say();'
     '   for (const ms of waits) { tick(ms); await settle(); say(); } return seen; };'
     ' return { back: await run([cut, signed("admin")], [2999, 1, 60000]), viewer: await run([busy, signed("viewer")], [3000]), nobody: await run([busy, { enabled: true, authenticated: false }], [3000]),'
     '   long: await run([cut, busy, cut, { enabled: false }], [3000, 5999, 1, 11999, 1, 60000]), first: await run([signed("viewer")], [60000]), routing: await run([cut, signed("admin")], [3000], true) }; })()',
     '{"back":[[1,null,true,false],[1,null,true,false],[2,"admin",true,true],[2,"admin",true,true]],"viewer":[[1,null,true,false],[2,"viewer",false,true]],"nobody":[[1,null,true,false],[2,"",false,false]],'
     '"long":[[1,null,true,false],[2,null,true,false],[2,null,true,false],[3,null,true,false],[3,null,true,false],[4,"admin",true,false],[4,"admin",true,false]],"first":[[1,"viewer",false,true],[1,"viewer",false,true]],'
     '"routing":[[1,null,true,false],[2,"admin",true,true]]}',
     "#753: ответ «кто вошёл» потерян — страница спрашивает ещё раз через 3 с, потом через 6 и 12, пока не ответят, и чип с именем появляется с ответом; пока ответа нет, «Питание» ведёт себя как у администратора; "
     "пришёл ответ «гость» или «никто не вошёл» — закрыто; negative: после ответа не спрашивает больше никогда"),
    ("board_who_looks_does_not_hang_on_one_question", '', 'await (async () => { reset(); st.ui.accountRole = null; const { fetch, AbortSignal: { timeout } } = globalThis; let asked = 0;'
     ' AbortSignal.timeout = (ms) => { const giving = new AbortController(); setTimeout(() => giving.abort(new Error("given up")), ms); return giving.signal; };'
     ' globalThis.fetch = (path, opts = {}) => path !== "/api/auth/me" ? fetch(path, opts) : ++asked > 1 ? fetch(path, opts) : new Promise((_, refuse) => opts.signal?.addEventListener("abort", () => refuse(opts.signal.reason)));'
     ' try { await bootBoard(); const seen = []; for (const ms of [14999, 1, 2999, 1]) { tick(ms); await settle(); seen.push([asked, st.ui.accountRole]); } return seen; } finally { globalThis.fetch = fetch; AbortSignal.timeout = timeout; } })()',
     '[[1,null],[1,null],[1,null],[2,"admin"]]',
     "#753: на вопрос «кто вошёл» не отвечают вовсе — через 15 с страница его бросает и ещё через 3 с спрашивает снова: соединение без ответа не держит её до перезагрузки"),
    ("board_header_buttons", '', 'await (async () => { await bootBoard(); fire("systemInfoBtn", "click"); fire("usageStatsBtn", "click"); await settle(); return [globalThis.location.href, names().filter((x) => x === "openUsageStatsModal"), ["gemmaTextBoostBtn", "gemmaVisionBtn", "textOnlyBtn", "revertBtn"].filter((id) => Object.keys(E(id).listeners).length)]; })()',
     '["/system",["openUsageStatsModal"],[]]',
     "кнопки заголовка: System — переход, статистика; negative: кнопки классической формы (gemma text/vision, «без mmproj», откат) ничем не связаны — форма ушла с ячейками контроллера (шаг 6.9)"),
    ("board_incidents_button", '', 'await (async () => { await bootBoard(); fire("boardIncidentsBtn", "click"); await settle(); return names().filter((x) => x === "openIncidentsModal").length; })()',
     '1',
     "⚠ в строке Pools открывает окно инцидентов — привязан один раз при загрузке, а не при каждой перерисовке узла контроллера"),
    ("board_confirm_trio", '', 'await (async () => { await bootBoard(); fire("confirmCancel", "click"); let ran = 0; st.ui.pendingConfirm = () => ran++; fire("confirmDelete", "click"); fire("confirmOverlay", "click", { target: { id: "confirmOverlay" } }); fire("confirmOverlay", "click", { target: { id: "inner" } }); return [names().filter((x) => x === "closeConfirmModal").length, ran]; })()', '[2,1]', "общий confirm: отмена и подложка закрывают, содержимое — нет, подтверждение зовёт pendingConfirm"),
    ("escape_priority_confirm_then_nothing", '', 'await (async () => { await bootBoard(); const n0 = names().length; E("confirmOverlay").hidden = false; E("topologyLlamaEditOverlay").hidden = false; docFire("keydown", { key: "Escape" }); const a = names().slice(-1)[0]; E("confirmOverlay").hidden = true; docFire("keydown", { key: "Escape" }); docFire("keydown", { key: "Escape" }); return [a, names().length - n0, E("topologyLlamaEditOverlay").hidden]; })()',
     '["closeConfirmModal",1,false]', "Escape: сначала confirm; negative: дальше ничего не зовётся — диалога настроек сборки больше нет (issue #195), а оверлей прежнего редактора контроллера никто не закрывает (шаг 6.9)"),
    ("ctrl_enter_saves_nothing_since_the_dialog_left", '', 'await (async () => { await bootBoard(); const n0 = names().length; let p = 0; docFire("keydown", { key: "Enter", ctrlKey: true, preventDefault: () => p++ }); await settle(); docFire("keydown", { key: "Enter", metaKey: true, preventDefault: () => p++ }); await settle(); return [p, names().length - n0, names().includes("submitRemoteLlamaStart")]; })()',
     '[0,0,false]', "negative: Ctrl/⌘+Enter больше не сохраняет — экран настроек ушёл (issue #195), «Применить» живёт в подвале вкладки; событие не гасится и ничего не зовёт"),
    ("editor_home_binds_no_escape", '', 'await (async () => { await bootBoard(); return [(E("cellEditorHome").listeners.keydown || []).length, (E("cellEditor").listeners.keydown || []).length, (E("topologyLlamaEditOverlay").listeners.keydown || []).length]; })()', '[0,0,0]',
     "negative: на доме редактора (cellEditorHome), на самом узле и на оверлее прежнего редактора контроллера слушателя Escape нет — диалог ушёл (issue #195), закрывать нечего; вкладка не экран"),
    ("resize_and_scroll_redraw_only_on_board", '', 'await (async () => { await bootBoard(); winListeners.resize[0](); winListeners.scroll[0](); const a = names().filter((x) => x === "drawTopologyCables").length; setv("topology-render.activeView", "system"); winListeners.resize[0](); winListeners.scroll[0](); return [a, names().filter((x) => x === "drawTopologyCables").length]; })()', '[2,2]',
     "resize и scroll перерисовывают кабели на виде доски; на другом виде — нет"),
    ("column_scroll_redraws_cables_on_the_boards_columns_only", '',
     'await (async () => { await bootBoard(); const scroll = (docListeners.scroll || [])[0]; const count = () => names().filter((x) => x === "drawTopologyCables").length;'
     ' const column = { target: { classList: { contains: (c) => c === "board-scroll", toggle: () => {} } } }, other = { target: { classList: { contains: () => false } } };'
     ' scroll.fn(column); const a = count(); scroll.fn(other); scroll.fn({ target: null }); const b = count();'
     ' setv("topology-render.activeView", "system"); scroll.fn(column); return [(docListeners.scroll || []).length, scroll.capture, a, b, count()]; })()',
     '[1,true,1,1,1]',
     "the board's columns scroll on their own (1.3.548) and an element's scroll does not bubble: the document hears it on the way down (capture), and the "
     "cables are drawn again when the scrolling thing is a column of the board; negative: a list or a terminal inside a card, or a scroll with no target, "
     "draws nothing; on another view nothing is drawn either"),
    ("a_column_of_the_board_that_is_not_at_its_top_is_scrolled", '',
     'await (async () => { await bootBoard(); const scroll = (docListeners.scroll || [])[0]; const marks = new Set();'
     ' const column = (top) => ({ target: { scrollTop: top, classList: { contains: (c) => c === "board-scroll", toggle: (c, f) => { if (f) marks.add(c); else marks.delete(c); } } } });'
     ' const col = column(40); scroll.fn(col); const down = [...marks]; col.target.scrollTop = 0; scroll.fn(col); const up = [...marks];'
     ' scroll.fn({ target: { scrollTop: 40, classList: { contains: () => false, toggle: () => marks.add("WRONG") } } }); return [down, up, [...marks]]; })()',
     '[["scrolled"],[],[]]',
     "a column of the board that is not at its top is `scrolled` — its title, which stays at the top while the column scrolls, then has its strip (columns.css); "
     "negative: back at the top the mark goes; a list or a terminal scrolling inside a card is not marked"),
    # Issue #83 (2026-11-14): the machines' column title stood over the cloud providers' accounts; it names the section at the body's top now.
    ("a_column_scroll_asks_its_title_for_the_section", '',
     'await (async () => { await bootBoard(); const scroll = (docListeners.scroll || [])[0]; const asked = () => globalThis.__calls.filter((c) => c[0] === "COLUMN_HEADS.follow");'
     ' scroll.fn({ target: { id: "machines-body", scrollTop: 900, classList: { contains: (c) => c === "board-scroll", toggle: () => {} } } }); const board = asked();'
     ' scroll.fn({ target: { id: "a-list", scrollTop: 900, classList: { contains: () => false, toggle: () => {} } } }); scroll.fn({ target: null });'
     ' return [board, asked(), (docListeners.scroll || []).length]; })()',
     '[[["COLUMN_HEADS.follow","machines-body"]],[["COLUMN_HEADS.follow","machines-body"]],1]',
     "a board column's scroll asks its title for the section the body shows at its top (board-heads.js, issue #83: «Machines» stood over the cloud "
     "providers), from the one listener the column's scroll has; negative: a list scrolling inside a card, or a scroll with no target, asks nothing"),
    ("resize_observer_on_board", 'globalThis.__q[".topology-board"] = { id: "board" }; globalThis.__qa[".topology-board .board-scroll"] = [{ id: "machines" }, { id: "clients" }];',
     'await (async () => { await bootBoard(); globalThis.__ro.cb(); const followed = globalThis.__calls.filter((c) => c[0] === "COLUMN_HEADS.follow").map((c) => c[1]);'
     ' return [globalThis.__ro.target.id, names().filter((x) => x === "drawTopologyCables").length, followed]; })()', '["board",1,["machines","clients"]]',
     "наблюдатель размера доски перерисовывает кабели и спрашивает заголовки столбцов (#787): столбец, который прокрутили до провайдеров, в узком окне не прокручивается, и над машинами стояло «Облачные провайдеры»"),
    ("classic_and_te_forms_unbound", '', 'await (async () => { await bootBoard(); return ["configForm", "MODEL_FILE", "MMPROJ_FILE", "OFFLOAD_MMPROJ", "SPEC_DRAFT_MODEL_FILE", "SPEC_ENABLED", "CHAT_TEMPLATE_FILE", "LLAMA_MODELS_DIR", "topologyLlamaEditForm", "te-MODEL_FILE", "te-MMPROJ_FILE", "te-OFFLOAD_MMPROJ", "te-SPEC_DRAFT_MODEL_FILE", "te-SPEC_ENABLED", "te-CHAT_TEMPLATE_FILE"].filter((id) => Object.keys(E(id).listeners).length); })()',
     '[]', "negative: ни поля классической формы одиночного сервера, ни поля редактора ячеек контроллера (te-) никто не слушает — обе ушли с его ячейками в шаге 6.9"),
    ("click_delegate_cloud_only", '', 'await (async () => { await bootBoard(); const n0 = names().length; const dd = { hidden: false }; globalThis.__qa[".port-dropdown:not([hidden])"] = [dd]; docFire("click", { target: { closest: (s) => s === "[data-topo-add-cloud]" ? {} : null, id: "" } }); docFire("click", { target: { closest: (s) => s === "[data-topo-edit-close]" ? {} : null, id: "" } }); docFire("click", { target: { closest: () => null, id: "topologyLlamaEditOverlay" } }); docFire("click", { target: { closest: () => null, id: "topologyLlamaEditSaveRestart" } }); await settle(); return [dd.hidden, globalThis.__calls.slice(n0)]; })()',
     '[false,[]]', "negative: «＋ New pool» на главной доске больше ничего не открывает — новый пул делают в Маршрутизации (2026-10-12); выпадашки портов классической формы, закрытие, подложка и «сохранить и перезапустить» прежнего редактора контроллера тоже ничего не делают"),
    ("action_and_view_buttons_unbound_focusout_delays", 'globalThis.__qa["[data-action]"] = [{ dataset: { action: "restart" }, listeners: {}, addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); } }]; globalThis.__qa["[data-view-tab]"] = [{ dataset: { viewTab: "system" }, listeners: {}, addEventListener(t, fn) { (this.listeners[t] ||= []).push(fn); } }];',
     'await (async () => { await bootBoard(); const bound = [Object.keys(globalThis.__qa["[data-action]"][0].listeners).length, Object.keys(globalThis.__qa["[data-view-tab]"][0].listeners).length]; docFire("focusout"); const before = names().includes("flushPendingTopologyRender"); tick(60); return [bound, before, names().includes("flushPendingTopologyRender")]; })()',
     '[[0,0],false,true]', "negative: кнопки действий одиночного сервера и вкладки вида не связаны — классический вид ушёл; focusout сбрасывает отложенный рендер через 60 мс, не сразу"),
    ("standalone_boot_draws_the_pools_board", 'globalThis.ROUTER_STANDALONE = true; globalThis.location.search = "?id=router:b";',
     'await (async () => { globalThis.__liveBeat = null; await bootBoard(); const n = names(); const beat = globalThis.__liveBeat; const before = names().filter((x) => x === "refreshRoutingState").length; beat?.[1]?.(); const read = names().filter((x) => x === "refreshRoutingState").length - before; globalThis.__beatSeen = [beat?.[0], read, n.includes("refreshRoutingState")]; return [n.includes("renderAll"), n.includes("bindMonitorDrawer"),'
     ' n.includes("renderTopology"), n.includes("startTopologyMonitor"), globalThis.__hidden, document.body.dataset.tState, calls(), globalThis.__beatSeen]; })()',
     '[false,false,true,true,1,"ready",["/api/auth/me","/health"],[1500,1,false]]',
     "Маршрутизация (2026-10-12: доска пулов, pool-board.js): без доски и монитор-ящика; рендер, монитор, такт 1,5 с, читающий топологию (1.3.691: подпись «Обслуживает сейчас» стояла до перезагрузки), лоадер спрятан, ready; версия из /health; "
     "negative: ?id= роутера больше ничего не называет — ни ui-идентификаторов роутера, ни вьюпорта холста"),
    # Issue #754: a tile of a card on Routing switches its group on, so the page can read the groups and the machines again at once, not on their beat;
    # and a model's long name goes under the hand, as the name of the Model step does on a machine's page.
    ("standalone_reads_again_after_a_group_s_press", 'globalThis.ROUTER_STANDALONE = true;',
     'await (async () => { const { POOL_BOARD } = await import(pathToFileURL(process.env.JS_ROOT + "/pool-board.js").href); const { PATH_LINE } = await import(pathToFileURL(process.env.JS_ROOT + "/launch-path-line.js").href);'
     ' const asked = []; let met = 0; PATH_LINE.met = () => { met += 1; }; const topologies = () => names().filter((x) => x === "refreshTopology").length;'
     ' try { await bootBoard(); globalThis.__stubReturns["polling.refreshOnDemand"] = async (...a) => { asked.push(a); return true; };'
     '   await POOL_BOARD.refresh(); const before = topologies(); await POOL_BOARD.reread(); docFire("pointerover", { target: { closest: () => null } }); return [asked, topologies() - before, met]; }'
     ' finally { delete PATH_LINE.met; globalThis.__stubReturns["polling.refreshOnDemand"] = async () => true; } })()',
     '[[[true]],1,1]',
     "#754: «Включить» на плитке карты сразу перечитывает группы и машины, а длинное имя модели узнаёт о мыши"),
    ("standalone_topology_refused", 'globalThis.ROUTER_STANDALONE = true; globalThis.__stubReturns["topology-render.refreshTopology"] = async () => { throw new Error("controller is down"); };',
     'await (async () => { await bootBoard(); await settle(); return [document.body.dataset.tState, document.body.dataset.tStateDetail, globalThis.__hidden, E("toast").textContent,'
     ' names().includes("renderTopology"), names().includes("startTopologyMonitor"), names().includes("scheduleLiveRefresh")]; })()',
     '["error","controller is down",1,"controller is down",false,false,false]',
     "negative: топологию не прочитать — состояние error с причиной, лоадер спрятан, тост; ни рендера, ни монитора"),
    ("standalone_confirm_and_escape", 'globalThis.ROUTER_STANDALONE = true;', 'await (async () => { await bootBoard(); E("confirmOverlay").hidden = false; docFire("keydown", { key: "Escape" }); fire("confirmCancel", "click"); return names().filter((x) => x === "closeConfirmModal").length; })()', '2', "Маршрутизация: общий confirm закрывается Escape и отменой"),
    # The review of !1202, finding 2: the line of the Settings step went to the controller with no engine ID and no machine, so the controller
    # showed the line of the engine's first ID and checked no version folder there. The panel's own reading (`readCommand`) of the launch the
    # builder holds, through the page's preview: the request it sends, as the page sends it — on fields and on values.
    ("board_settings_line_names_the_engine_id_and_the_machine", '',
     'await (async () => { const mb = await import(pathToFileURL(process.env.JS_ROOT + "/machine-build.js").href); const b = mb.MACHINE_BUILD; const out = {};'
     ' const ask = async (values) => { await bootBoard(); b.reset(); onE1();'
     '   Object.assign(b, { warnings: {}, host: "box", model: "Zeta", sets: [], picked: { engine: "E1", quant: "Zeta/Q4/z.gguf", params: "" },'
     '     held: { engine: { key: "E1", runner: "llama-server", name: "llama.cpp" }, quant: { name: "Q4", sizeGb: 1 }, params: null } });'
     '   b.drawn.runners = { rows: [{ id: "llama-server", modelField: "MODEL_FILE" }], gate: () => ({ ok: true }) };'
     '   setv("launch-config.LaunchConfig", { caravan: () => ({ state: "values", id: "E1", values: {} }), of: (o) => ({ config: { MODEL_FILE: o.file, RUNNER: o.runner }, cacheModels: true, values, skipped: [] }) });'
     '   globalThis.__stubReturns["remote-cells.cellConfigChecked"] = (config) => ({ config, refused: "" });'
     '   globalThis.__fetchReply["/api/llama-command-preview"] = { ok: true, tokens: ["llama-server"], owners: [null] };'
     '   await b.panel.line.ask(b.launch(), () => {});'
     '   const r = globalThis.__fetchCalls.filter((c) => c.path === "/api/llama-command-preview").map((c) => JSON.parse(c.body)); reset(); return r; };'
     ' out.fields = await ask(null); out.values = await ask({ "u-window": "16384" }); b.reset(); return out; })()',
     json.dumps({
         "fields": [{"config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server"}, "runnerCommand": True, "engineId": "E1", "hostId": "box"}],
         "values": [{"config": {"MODEL_FILE": "Zeta/Q4/z.gguf", "RUNNER": "llama-server"}, "runnerCommand": True, "values": {"u-window": "16384"},
                     "engineId": "E1", "hostId": "box"}],
     }),
     "!1202 находка 2: строка шага настроек спрошена у контроллера с айдишником, который выбрало окно, и машиной, для которой собран запуск, "
     "и на полях, и на значениях — тело запроса страницы; раньше в нём не было ни айдишника, ни машины"),
]


_fail = []


def check(cond, msg):
    print(("  ok  " if cond else " FAIL ") + msg)
    if not cond:
        _fail.append(msg)


def main():
    # 23 since step 6.9: the controller's own cell editor and classic form went,
    # and the pins that watched their bindings folded into negatives.
    if len(PINS) < 23:
        print(f"js main FAILED: всего {len(PINS)} пинов — снимок урезан")
        return 1
    node = find_node()
    if node is None:
        print("js main: SKIPPED — node не найден: " + ", ".join(node_search_paths()))
        return 0

    def blocks(pins, sink):
        return [f"try {{ reset(); {setup}\n  {sink}[{json.dumps(pid)}] = {expr}; }} "
                f"catch (e) {{ {sink}[{json.dumps(pid)}] = {{ __threw: String(e && e.message || e) }}; }}"
                for pid, setup, expr, _exp, _msg in pins]

    # Pins don't depend on each other: the same set run in reverse order
    # must give the same values.
    probe = (PREAMBLE + "\n".join(blocks(PINS, "out")) + "\nconst rev = {};\n"
             + "\n".join(blocks(list(reversed(PINS)), "rev"))
             + emit("{ out, rev }"))
    harness = ROOT / "scripts" / "_js_harness.mjs"
    path = ROOT / "scripts" / ".probe_js_main.tmp.mjs"
    path.write_text(probe)
    try:
        env = {**os.environ, "JS_ROOT": str(ROOT / "static" / "js"), "JS_STUBS": STUBS,
               "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC"}
        run = subprocess.run(
            probe_args(node, harness, path), capture_output=True, text=True, env=env, cwd=ROOT, timeout=120)
    finally:
        path.unlink(missing_ok=True)
    if run.returncode != 0:
        print(run.stdout); print(run.stderr)
        print(f"js main FAILED: node вышел с кодом {run.returncode}")
        return 1
    both = json.loads(run.stdout.strip().splitlines()[-1])
    got, rev = both["out"], both["rev"]
    print("main: загрузка доски и Маршрутизации, привязки, клавиши, перетаскивание:")
    for pid, _s, _e, expected, msg in PINS:
        want, have = json.loads(expected), got.get(pid, "\0missing")
        check(have == want, msg if have == want else
              f"{msg}\n        ожидалось {json.dumps(want, ensure_ascii=False)[:200]}"
              f"\n        получено  {json.dumps(have, ensure_ascii=False)[:200]}")
        if have != rev.get(pid, "\0missing"):
            _fail.append(f"пин {pid} зависит от порядка")
    print(f"порядок: {len(PINS)} пинов дают те же значения в обратном порядке" if not _fail else "")
    print()
    if _fail:
        print(f"FAILED ({len(_fail)}):")
        for m in _fail:
            print("  - " + m.splitlines()[0])
        return 1
    print(f"js main OK: настоящий модуль в node, {len(PINS)} пинов входа значениями")
    return 0


if __name__ == "__main__":
    sys.exit(main())
