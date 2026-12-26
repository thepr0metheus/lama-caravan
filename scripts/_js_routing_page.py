"""The page of Routing drawn over a made-up caravan: what the pins of its parts stand on (issue #754).

The real page (static/js/pool-board.js) is drawn in Node with the real modules, over what the controller answers: the topology with its pools and the row
of each that takes the next request, the on-demand groups (`GET /api/on-demand/groups`) and the monitor's requests. A pin says what it changes and reads what
a person sees. The Models column is read by test_js_pool_tiles.py, the pools' rows and «Напрямую» by test_js_pool_rows.py, the panel below by
test_js_pool_panel.py.

`PREAMBLE` is the JS that _js_pins.py puts before the pins. A module of one string and not a class: it keeps no state and decides nothing.
"""

PREAMBLE = r"""
import "./_js_globals.mjs";
import { Page, seen } from "./_js_dom.mjs";
import { pathToFileURL } from "node:url";
globalThis.CSS = { escape: (s) => String(s) };
const j = (p) => import(pathToFileURL(process.env.JS_ROOT + "/" + p).href);
const st = await j("state.js");
const I = await j("i18n.js");
const { PoolBoard } = await j("pool-board.js");
const { PathLine } = await j("launch-path-line.js");
const { ACTIVITY_SEEN } = await j("topology-activity.js");
await I.setLang("ru");
const NOW = 1766484240;   // 2025-12-23 10:04 UTC
const reset = () => {};

const GPU = (index, name, total, free) => ({ index, name: "NVIDIA GeForce " + name, memoryTotalMiB: String(total), memoryUsedMiB: String(total - free), memoryFreeMiB: String(free) });
const GPUS = [GPU(0, "RTX 3090", 24576, 21197), GPU(1, "RTX 5090", 32607, 9216)];
const RUN = (card, mib, seconds, over = {}) => ({ state: "measured", at: 700, healthSeconds: seconds, vramMiB: [{ card, mib }], ramMiB: 4096, ...over });
const FIT = (...takes) => ({ by: "lastRun", takes, refused: [], words: null });

// An assembly of a group as the answer gives it, off the cards until a pin says otherwise. Its model is named by `id`, as its output is.
const cell = (id, over = {}) => ({ cellId: "c-" + id, output: "mm:" + id, name: id, lastRun: { state: "unmeasured" }, mark: "held", card: null, goes: { card: null, reason: "busy" },
  queue: { waiting: 0, waitingSince: null, running: 0, lastDoneAt: null }, waits: null, cardFit: FIT(1), ...over });
const lane = (card, ...holders) => ({ card, state: "steady", holders: holders.map((id) => ({ cellId: "c-" + id, since: NOW - 900 })), next: null, since: null });
const group = (id, cards, cells, over = {}) => ({ id, hostId: "hotel", cards, sliceMinutes: 1, waitSeconds: 10, on: true, heldBy: [], admits: [], cells,
  switch: { state: "steady", holders: [], next: null, since: null, history: [], lanes: cards.map((card) => lane(card, ...cells.filter((c) => c.card === card).map((c) => c.name))) }, ...over });

// A machine: its models by name — what the scout says of each (`word`) and of its assemblies (`cells`: what it holds on each card, how it fell). Of a model that failed
// its assembly says `error`: the two lists of one report have words of their own (issue #772).
const PHASE = { failed: "error" };
const machine = (models, over = {}) => {
  const node = { id: "hotel", name: "sabre", ip: "10.0.0.5", online: true, lastSeen: NOW - 1, gpus: GPUS, engines: [], ...over };
  const cellsOf = (id, m) => Object.entries(m.cells || { ["c-" + id]: m });
  node.entryModels ??= Object.entries(models).map(([id, m]) => ({ id, state: m.word || "stopped", loading: !!m.loading, slots: 1, copies: cellsOf(id, m).map(([c]) => ({ id: c, slots: 1, busy: 0 })) }));
  node.servers ??= Object.entries(models).flatMap(([id, m]) => cellsOf(id, m).map(([c, s]) => ({ cellId: c, phase: s.phase || PHASE[m.word] || m.word || "stopped", gpuIndexes: Object.keys(s.mem || {}).map(Number), gpuMem: s.mem || {}, crash: s.crash || null, lastError: s.error || null })));
  return { node, outs: Object.entries(models).map(([id, m]) => ({ id: "mm:" + id, upstreamType: "machine", upstreamHost: node.ip, upstreamPort: 8092, upstreamModel: id, label: id, hostId: node.id, jobs: m.jobs || ["llm"] })) };
};

// An account of a provider. A row of a pool is said by one word: «north» — the machine's model, «@plan/sol» — the model of that account, "" — no rope; OFF(…) — switched off.
const ACCOUNT = (id, name, over = {}) => ({ id, name, accountType: "openai-subscription", subscription: true, hasCredential: true, ...over });
const OFF = (row) => ({ row, enabled: false });
const step = (said, at) => {
  const { row, enabled } = typeof said === "string" ? { row: said, enabled: true } : said, id = "r" + (at + 1), [account, ...model] = row.slice(1).split("/");
  if (row.startsWith("@")) return { id, enabled, kind: "account", accountId: account, model: model.join("/") };
  return { id, enabled, kind: row ? "output" : "open", output: row ? "mm:" + row : "" };
};
// Who takes the next request of a pool, as the controller says it: its row by number, nobody, or that it is not known — with its word on the rows (`{r2: "stopped"}`).
const TAKES = (row, reasons = {}) => ({ answer: "row", stepId: "r" + row, reasons });
const NOBODY = (reasons = {}) => ({ answer: "nobody", reasons });
const UNKNOWN = (why, more = {}) => ({ answer: "unknown", why, ...more });

// `next` — the answers in the order of `pools`; the pools are p0, p1, …
const page = ({ machines = [], groups = [], said, pools = [], next = [], accounts = [], catalog = [], admin = true, requests = [], proxies = [], refuse = null, now = NOW } = {}) => {
  const answers = (list) => Object.fromEntries(list.map((answer, i) => ["p" + i, answer]));
  const top = { nodes: machines.map((m) => m.node), routers: [{ id: "router:default", outputs: machines.flatMap((m) => m.outs) }], cloudAccounts: accounts, proxies, liveCatalog: catalog,
    pools: pools.map(([name, ...rows], i) => ({ id: "p" + i, name, steps: rows.map(step) })), poolsRuntime: { available: true, pools: {}, events: [], next: answers(next) } };
  st.setTopology(top);
  st.ui.accountRole = admin ? "admin" : "viewer";
  const log = { calls: [] };
  const world = { top, log, said: said === undefined ? { answer: { ok: true, groups }, at: 1 } : said, refuse, requests, now };
  const doc = new Page("");
  world.board = new PoolBoard({ notify: () => {}, confirm: async () => true, apply: () => {}, win: globalThis, doc, slots: () => ({}), now: () => world.now * 1000, onDemand: () => world.said,
    // `world.silentSince` — since when the controller does not answer, ms.
    silence: { get since() { return world.silentSince ?? null; } },
    agents: () => ({ client: { routeId: "client", active: world.requests.filter((one) => !one.finishedAt), recent: world.requests.filter((one) => one.finishedAt) } }),
    call: async (path, o) => { log.calls.push(o?.body === undefined ? [path] : [path, typeof o.body === "string" ? JSON.parse(o.body) : o.body]);
      if (world.refuse) throw Object.assign(new Error(world.refuse.error), { data: world.refuse }); return { ok: true, answer: world.said?.answer }; } });
  world.root = doc.body;
  world.board.root = doc.body;
  world.draw = () => { doc.body.innerHTML = world.board.html(top); return world; };
  // The controller said otherwise since, and the monitor's beat came: nothing is drawn anew.
  world.beat = (list = null) => { if (list) top.poolsRuntime.next = answers(list); return world.board.paintLive(); };
  return world.draw();
};
// A request as the monitor lists it: of a pool's row (`p0/r1`), or of a model called straight (`live:mm:a`); `queue` — it waits for its model.
const ask = (way, model, over = {}) => ({ id: way + model, route: "client", routeId: "client", phase: over.queue ? "queued" : "streaming", cloudPoolId: way.startsWith("live:") ? way : way.split("/")[0], poolStepId: way.startsWith("live:") ? "" : way.split("/")[1],
  routedOutputId: "mm:" + model, upstream: "10.0.0.5:8092/" + model, slotAt: over.queue ? null : NOW - 5, ...over });
const QUEUED = (left, over = {}) => ({ queue: { since: NOW - 6, leaveAt: left === null ? null : NOW + left, leaveTo: "row", position: 0, ...over } });

const text = (el) => (el ? seen(el) : null);
const all = (el, hook) => el.querySelectorAll('[data-t="' + hook + '"]');
const host = (w, at = 0) => all(w.root, "pb-machine")[at];
const settle = async () => { for (let i = 0; i < 8; i += 1) await new Promise((done) => setImmediate(done)); };
const press = async (w, selector) => { const el = w.root.hit(selector); await w.board.click({ target: el, preventDefault() {}, stopPropagation() {} }); await settle(); };

// What the owner's page showed on 2026-12-22, with names of this file's own: two groups, one live model in the group of the big card, 73 stopped ones, a subscription, and
// the pools with the row of each that the controller names.
const STOPPED = Object.fromEntries(Array.from({ length: 73 }, (_, i) => ["old-" + String(i + 1).padStart(2, "0"), {}]));
const MODELS = () => ({ ear: { word: "running", jobs: ["asr"], cells: { "c-ear": { mem: { 0: 291 } }, "c-ear2": { mem: { 0: 291 } } } }, voice: { word: "running", jobs: ["asr"], mem: { 0: 2336 } },
  south: {}, north: { word: "running", mem: { 1: 22976 } }, east: {}, ...STOPPED });
const SMALL = () => group("g0", [0], [cell("ear", { mark: "open", card: 0 }), cell("voice", { mark: "open", card: 0 })]);
const BIG = (over = {}, cells = {}) => group("g1", [1], [cell("south", { lastRun: RUN(1, 31666, 24.8), ...cells.south }), cell("north", { mark: "open", card: 1, lastRun: RUN(1, 21342, 16.2), ...cells.north }),
  cell("east", { lastRun: RUN(1, 26966, 16.6), ...cells.east })], over);
const POOLS = [["agents", "", "", "@plan/sol"], ["conductor", "", ""], ["first pool", "north", "south", "old-01", "@plan/sol"], ["coder", "south", "north", "old-01"], ["hearing", "ear"], ["helper", "old-01", "north"]];
const NEXT = () => [TAKES(3), NOBODY(), TAKES(1), TAKES(1), TAKES(1), TAKES(2)];
const OWNER = (over = {}) => page({ machines: [machine(MODELS())], groups: [SMALL(), BIG()], pools: POOLS, next: NEXT(), accounts: [ACCOUNT("plan", "Plan")], ...over });
// One group on GPU 1 and nothing else: what a pin changes is all there is. Its one pool names every model, in their order.
const ONE = (models, cells, over = {}, more = {}) => page({ machines: [machine(models, more.node)], groups: [group("g1", [1], cells, over)], pools: [["pool", ...Object.keys(models)]], ...more });
const HELD = (id, over = {}) => ({ heldBy: [{ cellId: "c-" + id, name: id, cards: [1], barred: null, stopping: false, ...over }] });
"""
